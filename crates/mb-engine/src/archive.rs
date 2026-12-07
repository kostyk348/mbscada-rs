//! Архив трендов: кольцевой буфер в памяти + append-only файл на диске.
//!
//! Зачем: до этого значения жили только в снапшоте — «что было час назад»
//! ответить было нечем. Наладчику нужен тренд за смену и выгрузка для отчёта.
//!
//! Формат файла (ноль зависимостей, little-endian, append-only):
//! ```text
//! "MBARC 1"            8 байт
//! record × N           18 байт: ts_ms u64 | poll_id u32 | addr u16 | value f32
//! ```
//! Запись невалидного «хвоста» (обрыв питания) обрезается при загрузке.
//!
//! Память ограничена `max_points` на серию — старые точки вытесняются
//! (кольцо). Размер файла ограничивает вызывающий (`rotate_bytes`):
//! при превышении архив переименовывается в `.1` и начинается заново.

use std::collections::{HashMap, VecDeque};
use std::fs::{File, OpenOptions};
use std::io::{BufWriter, Read, Write};
use std::path::{Path, PathBuf};

const MAGIC: &[u8] = b"MBARC 1";
const REC: usize = 18;

/// Точка тренда.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Point {
    pub ts_ms: u64,
    pub value: f32,
}

#[derive(Debug)]
struct Series {
    points: VecDeque<Point>,
}

/// Архив: серии по ключу `(poll_id, addr)`.
pub struct Archive {
    series: HashMap<(u32, u16), Series>,
    max_points: usize,
    path: Option<PathBuf>,
    file: Option<BufWriter<File>>,
    bytes: u64,
    rotate_bytes: u64,
    dirty: usize,
}

impl Archive {
    /// Архив только в памяти (для тестов и «без файла»).
    pub fn memory(max_points: usize) -> Self {
        Self {
            series: HashMap::new(),
            max_points: max_points.max(2),
            path: None,
            file: None,
            bytes: 0,
            rotate_bytes: u64::MAX,
            dirty: 0,
        }
    }

    /// Архив с файлом: читает существующий хвост (до `max_points` на серию).
    pub fn open(path: impl AsRef<Path>, max_points: usize, rotate_bytes: u64) -> std::io::Result<Self> {
        let path = path.as_ref().to_path_buf();
        let mut a = Self {
            series: HashMap::new(),
            max_points: max_points.max(2),
            path: Some(path.clone()),
            file: None,
            bytes: 0,
            rotate_bytes: rotate_bytes.max(REC as u64 * 1024),
            dirty: 0,
        };
        a.load_existing()?;
        let mut f = OpenOptions::new().create(true).append(true).open(&path)?;
        let mut bytes = f.metadata()?.len();
        // Новый (пустой) файл должен начинаться с сигнатуры, иначе при
        // следующем открытии он выглядит «чужим» и данные отбрасываются.
        if bytes == 0 {
            f.write_all(MAGIC)?;
            f.flush()?;
            bytes = MAGIC.len() as u64;
        }
        a.bytes = bytes;
        a.file = Some(BufWriter::new(f));
        Ok(a)
    }

    fn load_existing(&mut self) -> std::io::Result<()> {
        let Some(p) = self.path.clone() else { return Ok(()) };
        let mut buf = Vec::new();
        match File::open(&p) {
            Ok(mut f) => {
                f.read_to_end(&mut buf)?;
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
            Err(e) => return Err(e),
        }
        if buf.len() < MAGIC.len() || &buf[..MAGIC.len()] != MAGIC {
            // Чужой/битый файл — начинаем заново, не теряя приложение.
            let _ = std::fs::write(&p, MAGIC);
            return Ok(());
        }
        let mut o = MAGIC.len();
        while o + REC <= buf.len() {
            let ts = u64::from_le_bytes(buf[o..o + 8].try_into().unwrap());
            let poll = u32::from_le_bytes(buf[o + 8..o + 12].try_into().unwrap());
            let addr = u16::from_le_bytes(buf[o + 12..o + 14].try_into().unwrap());
            let value = f32::from_le_bytes(buf[o + 14..o + 18].try_into().unwrap());
            self.push_mem(poll, addr, ts, value);
            o += REC;
        }
        Ok(())
    }

    fn push_mem(&mut self, poll_id: u32, addr: u16, ts_ms: u64, value: f32) {
        let s = self
            .series
            .entry((poll_id, addr))
            .or_insert_with(|| Series { points: VecDeque::new() });
        s.points.push_back(Point { ts_ms, value });
        while s.points.len() > self.max_points {
            s.points.pop_front();
        }
    }

    /// Записать точку: в память и (если файл есть) на диск.
    pub fn push(&mut self, poll_id: u32, addr: u16, ts_ms: u64, value: f32) {
        self.push_mem(poll_id, addr, ts_ms, value);
        if let Some(f) = self.file.as_mut() {
            let mut rec = [0u8; REC];
            rec[0..8].copy_from_slice(&ts_ms.to_le_bytes());
            rec[8..12].copy_from_slice(&poll_id.to_le_bytes());
            rec[12..14].copy_from_slice(&addr.to_le_bytes());
            rec[14..18].copy_from_slice(&value.to_le_bytes());
            if f.write_all(&rec).is_ok() {
                self.bytes += REC as u64;
                self.dirty += 1;
                // Сбрасываем на диск пачками, чтобы не бить по FS на каждой точке.
                if self.dirty >= 64 {
                    let _ = f.flush();
                    self.dirty = 0;
                    self.maybe_rotate();
                }
            }
        }
    }

    fn maybe_rotate(&mut self) {
        if self.bytes < self.rotate_bytes {
            return;
        }
        let Some(p) = self.path.clone() else { return };
        if let Some(f) = self.file.as_mut() {
            let _ = f.flush();
        }
        let old = p.with_extension("1");
        let _ = std::fs::rename(&p, &old);
        if let Ok(f) = OpenOptions::new().create(true).append(true).open(&p) {
            let _ = f.set_len(0);
            self.file = Some(BufWriter::new(f));
            self.bytes = 0;
        }
    }

    pub fn flush(&mut self) {
        if let Some(f) = self.file.as_mut() {
            let _ = f.flush();
        }
    }

    /// Запрос тренда: точки в диапазоне `[from_ms, to_ms]`, прореженные до `max_points`.
    /// Прореживание — равномерный шаг по индексам (первая и последняя точка всегда на месте).
    pub fn query(&self, poll_id: u32, addr: u16, from_ms: u64, to_ms: u64, max_points: usize) -> Vec<Point> {
        let Some(s) = self.series.get(&(poll_id, addr)) else {
            return Vec::new();
        };
        let sel: Vec<Point> = s
            .points
            .iter()
            .copied()
            .filter(|p| p.ts_ms >= from_ms && p.ts_ms <= to_ms)
            .collect();
        let limit = max_points.max(2);
        if sel.len() <= limit {
            return sel;
        }
        let step = (sel.len() as f64 / (limit - 1) as f64).max(1.0);
        let mut out = Vec::with_capacity(limit);
        let mut next = 0.0f64;
        for (i, p) in sel.iter().enumerate() {
            if i as f64 >= next {
                out.push(*p);
                next += step;
            }
        }
        if let Some(last) = sel.last() {
            if out.last().map(|p| p.ts_ms) != Some(last.ts_ms) {
                out.push(*last);
            }
        }
        out
    }

    /// Все ключи серий, по которым есть данные.
    pub fn series_keys(&self) -> Vec<(u32, u16)> {
        let mut v: Vec<(u32, u16)> = self.series.keys().copied().collect();
        v.sort_unstable();
        v
    }

    pub fn len(&self, poll_id: u32, addr: u16) -> usize {
        self.series.get(&(poll_id, addr)).map(|s| s.points.len()).unwrap_or(0)
    }

    pub fn is_empty(&self) -> bool {
        self.series.is_empty()
    }

    /// Выгрузка CSV: `тут_ms,poll,addr,value` по всем сериям в диапазоне.
    pub fn to_csv(&self, poll_id: Option<u32>, from_ms: u64, to_ms: u64) -> String {
        let mut out = String::from("ts_ms,poll,addr,value\n");
        let mut keys = self.series_keys();
        if let Some(p) = poll_id {
            keys.retain(|(id, _)| *id == p);
        }
        for (id, addr) in keys {
            for p in self.query(id, addr, from_ms, to_ms, usize::MAX) {
                out.push_str(&format!("{}, {}, {}, {}\n", p.ts_ms, id, addr, p.value));
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp_path(tag: &str) -> PathBuf {
        let mut p = std::env::temp_dir();
        p.push(format!("mbarc_test_{}_{}.bin", tag, std::process::id()));
        let _ = std::fs::remove_file(&p);
        p
    }

    #[test]
    fn push_and_query_range() {
        let mut a = Archive::memory(1000);
        for i in 0..10 {
            a.push(1, 10, 1000 + i as u64 * 100, i as f32);
        }
        let pts = a.query(1, 10, 1200, 1600, 1000);
        assert_eq!(pts.len(), 5, "точки 1200..1600 включительно");
        assert_eq!(pts.first().unwrap().ts_ms, 1200);
        assert_eq!(pts.last().unwrap().ts_ms, 1600);
        assert!(a.query(1, 11, 0, u64::MAX, 100).is_empty());
    }

    #[test]
    fn decimation_keeps_ends() {
        let mut a = Archive::memory(10_000);
        for i in 0..1000u64 {
            a.push(2, 5, i, i as f32);
        }
        let pts = a.query(2, 5, 0, 999, 50);
        assert!(pts.len() <= 51, "прорежено до 50: {}", pts.len());
        assert_eq!(pts.first().unwrap().ts_ms, 0);
        assert_eq!(pts.last().unwrap().ts_ms, 999);
    }

    #[test]
    fn ring_drops_oldest() {
        let mut a = Archive::memory(5);
        for i in 0..20u64 {
            a.push(3, 1, i, i as f32);
        }
        assert_eq!(a.len(3, 1), 5);
        let pts = a.query(3, 1, 0, u64::MAX, 100);
        assert_eq!(pts.first().unwrap().ts_ms, 15, "старые вытеснены");
    }

    #[test]
    fn persists_and_reloads() {
        let path = tmp_path("persist");
        {
            let mut a = Archive::open(&path, 1000, 1 << 20).unwrap();
            for i in 0..100u64 {
                a.push(7, 3, i, i as f32 * 0.5);
            }
            a.flush();
        }
        let a = Archive::open(&path, 1000, 1 << 20).unwrap();
        let pts = a.query(7, 3, 0, u64::MAX, 1000);
        assert_eq!(pts.len(), 100, "все точки после перезапуска");
        assert_eq!(pts.last().unwrap().value, 49.5);
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn csv_has_header_and_rows() {
        let mut a = Archive::memory(100);
        a.push(1, 1, 10, 1.5);
        a.push(1, 1, 20, 2.5);
        let csv = a.to_csv(Some(1), 0, u64::MAX);
        let lines: Vec<&str> = csv.lines().collect();
        assert_eq!(lines[0], "ts_ms,poll,addr,value");
        assert_eq!(lines.len(), 3);
        assert!(lines[1].starts_with("10, 1, 1, 1.5"));
    }

    #[test]
    fn corrupted_head_resets_file() {
        let path = tmp_path("corrupt");
        std::fs::write(&path, b"not an archive at all").unwrap();
        let mut a = Archive::open(&path, 100, 1 << 20).unwrap();
        a.push(1, 1, 5, 1.0);
        a.flush();
        let a2 = Archive::open(&path, 100, 1 << 20).unwrap();
        assert_eq!(a2.query(1, 1, 0, u64::MAX, 10).len(), 1);
        let _ = std::fs::remove_file(&path);
    }
}
