//! `mb-sim` — an in-memory Modbus slave.
//!
//! Applies request PDUs to four standard data areas (coils, discrete inputs,
//! holding registers, input registers) and produces response PDUs. Can also
//! serve Modbus/TCP on a background thread for integration tests.

use mb_proto::error::ExceptionCode;
use mb_proto::pdu::{decode_request, encode_response, Request, Response};
use mb_proto::{mbap, Result as ProtoResult};

pub mod net;

/// Default size of each register/bits area.
pub const DEFAULT_SIZE: usize = 65536;

/// Идентификация по умолчанию: FC17 по примеру §4.8 спецификации
/// (тип 0x41, индикатор 0xFF, hardware 0x10, software 0x02),
/// FC43 — объекты 0-2 как у типового счётчика.
const DEFAULT_SLAVE_ID: [u8; 4] = [0x41, 0xFF, 0x10, 0x02];
const DEFAULT_DEV_ID: [(u8, &str); 3] = [
    (0x00, "Acme"),
    (0x01, "EM-100"),
    (0x02, "2.01"),
];

/// A simulated Modbus device.
#[derive(Debug, Clone)]
pub struct Sim {
    pub unit: u8,
    pub coils: Vec<bool>,
    pub discrete: Vec<bool>,
    pub holding: Vec<u16>,
    pub input: Vec<u16>,
    /// Error simulator (отзыв v1.13): задержка ответа, мс (250 мс — типичный сценарий
    /// «ответ на первый запрос приходит во время второго»).
    pub delay_ms: u16,
    /// Молчать (не отвечать вообще) — имитация неисправной/отключённой шины.
    pub silent: bool,
    /// Принудительный exception-код вместо нормального ответа (1..=11).
    pub force_exc: Option<u8>,
    /// Идентификация устройства (mbmap §4.8): байты ответа FC17 Report Slave ID
    /// (slave id, индикатор запуска, доп. данные — то, что в руководстве идёт
    /// после «byte count»).
    pub slave_id_data: Vec<u8>,
    /// Объекты FC43 Read Device Identification: (object id, ASCII-строка).
    pub dev_id: Vec<(u8, String)>,
    /// Разметка диапазонов (п. 8): None — вся область 0..size валидна.
    pub ranges: Option<AreaRanges>,
}

impl Sim {
    /// Проверка запроса к области: если разметка задана — запрос целиком
    /// должен лечь в один диапазон области; иначе — прежняя проверка 0..len.
    fn check_area(
        ranges: Option<&AreaRanges>,
        area: u8,
        len: usize,
        addr: u16,
        qty: u16,
    ) -> std::result::Result<usize, ExceptionCode> {
        let a = Self::in_range(len, addr, qty)?;
        if let Some(rs) = ranges {
            let list = match area {
                0 => &rs.coils,
                1 => &rs.discrete,
                2 => &rs.holding,
                _ => &rs.input,
            };
            let end = addr as u32 + qty as u32;
            let covered = list.iter().any(|r| {
                (addr as u32) >= r.start as u32 && end <= r.start as u32 + r.qty as u32
            });
            if !covered {
                return Err(ExceptionCode::IllegalDataAddress);
            }
        }
        Ok(a)
    }

    /// Разрешена ли запись: без разметки — вся coils/holding; с разметкой —
    /// только в диапазон с writable = true, иначе exception 02.
    fn check_write(
        ranges: Option<&AreaRanges>,
        area: u8,
        addr: u16,
        qty: u16,
    ) -> std::result::Result<(), ExceptionCode> {
        if let Some(rs) = ranges {
            let list = match area {
                0 => &rs.coils,
                2 => &rs.holding,
                _ => return Err(ExceptionCode::IllegalDataAddress),
            };
            let end = addr as u32 + qty as u32;
            let ok = list.iter().any(|r| {
                r.writable
                    && (addr as u32) >= r.start as u32
                    && end <= r.start as u32 + r.qty as u32
            });
            if !ok {
                return Err(ExceptionCode::IllegalDataAddress);
            }
        }
        Ok(())
    }

    fn area_sizes(&self, area: u8) -> usize {
        match area {
            0 => self.coils.len(),
            1 => self.discrete.len(),
            2 => self.holding.len(),
            _ => self.input.len(),
        }
    }
}

/// Настраиваемые размеры областей (как «Address range» в Modbus Slave):
/// адреса валидны в `0..size`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DataSizes {
    pub coils: usize,
    pub discrete: usize,
    pub holding: usize,
    pub input: usize,
}

impl Default for DataSizes {
    fn default() -> Self {
        Self {
            coils: DEFAULT_SIZE,
            discrete: DEFAULT_SIZE,
            holding: DEFAULT_SIZE,
            input: DEFAULT_SIZE,
        }
    }
}

impl DataSizes {
    /// Одинаковый размер всех четырёх областей — обычный сценарий наладчика.
    pub fn uniform(n: usize) -> Self {
        let n = n.max(1);
        Self { coils: n, discrete: n, holding: n, input: n }
    }
}

/// Несколько slave-устройств на одном сервере: unit → своя карта данных.
///
/// В отличие от одиночного `Sim`, каждый unit отвечает СВОИМИ значениями,
/// а неизвестный unit молчит (мастер получает таймаут — так ведёт себя шина).
#[derive(Debug, Clone, Default)]
pub struct SimBank {
    units: std::collections::BTreeMap<u8, Sim>,
}

/// Диапазон валидных адресов одной области: [start, start+qty).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RangeSpec {
    pub start: u16,
    pub qty: u16,
    /// Смысл для coils/holding: разрешена ли запись (FC5/6/15/16).
    /// Для discrete/input всегда false (области только для чтения).
    pub writable: bool,
}

/// Разметка областей слейва («опросы слейв» как у мастера, отзыв v0.2 п. 8):
/// на каждый диапазон — какие адреса валидны и можно ли писать. None —
/// прежнее поведение: вся область 0..size, запись разрешена всюду.
#[derive(Debug, Clone, Default)]
pub struct AreaRanges {
    pub coils: Vec<RangeSpec>,
    pub discrete: Vec<RangeSpec>,
    pub holding: Vec<RangeSpec>,
    pub input: Vec<RangeSpec>,
}

impl AreaRanges {
    pub fn is_empty(&self) -> bool {
        self.coils.is_empty()
            && self.discrete.is_empty()
            && self.holding.is_empty()
            && self.input.is_empty()
    }
}

impl SimBank {
    pub fn new() -> Self {
        Self { units: std::collections::BTreeMap::new() }
    }

    /// Один slave (обратная совместимость с одиночным симулятором).
    pub fn single(sim: Sim) -> Self {
        let mut b = Self::new();
        b.insert(sim);
        b
    }

    pub fn insert(&mut self, sim: Sim) -> Option<Sim> {
        self.units.insert(sim.unit, sim)
    }

    /// Добавить устройство с настраиваемым размером областей.
    pub fn add_unit(&mut self, unit: u8, sizes: DataSizes) -> &mut Sim {
        let sim = Sim::with_sizes(unit, sizes);
        self.units.insert(unit, sim);
        self.units.get_mut(&unit).expect("just inserted")
    }

    /// Добавить устройство с разметкой диапазонов (п. 8): например
    /// FC3-изменяемые 34-89 и 105-211, FC4-только чтение 12-45 — по списку
    /// `ranges`; вне диапазонов — exception 02, запись только в RW-диапазоны.
    pub fn add_unit_layout(&mut self, unit: u8, sizes: DataSizes, ranges: AreaRanges) -> &mut Sim {
        let sim = Sim::with_layout(unit, sizes, if ranges.is_empty() { None } else { Some(ranges) });
        self.units.insert(unit, sim);
        self.units.get_mut(&unit).expect("just inserted")
    }

    pub fn remove(&mut self, unit: u8) -> Option<Sim> {
        self.units.remove(&unit)
    }

    pub fn get(&self, unit: u8) -> Option<&Sim> {
        self.units.get(&unit)
    }

    pub fn get_mut(&mut self, unit: u8) -> Option<&mut Sim> {
        self.units.get_mut(&unit)
    }

    pub fn units(&self) -> Vec<u8> {
        self.units.keys().copied().collect()
    }

    pub fn len(&self) -> usize {
        self.units.len()
    }

    pub fn is_empty(&self) -> bool {
        self.units.is_empty()
    }

    /// Запрос известному unit'у; `None` — такого устройства нет (молчание шины).
    pub fn apply(&mut self, unit: u8, req: &Request) -> Option<std::result::Result<Response, ExceptionCode>> {
        self.units.get_mut(&unit).map(|sim| sim.apply(req))
    }

    /// Обработать PDU от конкретного unit'а; `None` — ответа нет (unit не сконфигурирован,
    /// error simulator «молчать» или PDU не разобран).
    pub fn handle_pdu(&mut self, unit: u8, pdu: &[u8]) -> Option<Vec<u8>> {
        let sim = self.units.get_mut(&unit)?;
        sim.reply_pdu(pdu)
    }

    /// Error simulator: задержка ответа устройства (мс).
    pub fn delay_of(&self, unit: u8) -> u16 {
        self.units.get(&unit).map(|s| s.delay_ms).unwrap_or(0)
    }

    /// Error simulator устройства: задержка / молчание / принудительный exception.
    pub fn set_behavior(&mut self, unit: u8, delay_ms: u16, silent: bool, force_exc: Option<u8>) -> bool {
        match self.units.get_mut(&unit) {
            Some(sim) => {
                sim.delay_ms = delay_ms;
                sim.silent = silent;
                sim.force_exc = force_exc;
                true
            }
            None => false,
        }
    }
}

impl Sim {
    /// Пустое устройство с настраиваемыми размерами областей.
    pub fn with_sizes(unit: u8, sizes: DataSizes) -> Self {
        Self::with_layout(unit, sizes, None)
    }

    /// Пустое устройство с размерами и разметкой диапазонов (п. 8): массивы
    /// каждой области дорастают до конца самого дальнего диапазона.
    pub fn with_layout(unit: u8, sizes: DataSizes, ranges: Option<AreaRanges>) -> Self {
        let grow = |base: usize, list: &[RangeSpec]| {
            let m = list
                .iter()
                .map(|r| r.start as usize + r.qty as usize)
                .max()
                .unwrap_or(0);
            base.max(m).max(1).min(65536)
        };
        let (c, d, h, i) = match &ranges {
            Some(rs) => (
                grow(sizes.coils, &rs.coils),
                grow(sizes.discrete, &rs.discrete),
                grow(sizes.holding, &rs.holding),
                grow(sizes.input, &rs.input),
            ),
            None => (
                sizes.coils.max(1),
                sizes.discrete.max(1),
                sizes.holding.max(1),
                sizes.input.max(1),
            ),
        };
        Self {
            unit,
            coils: vec![false; c],
            discrete: vec![false; d],
            holding: vec![0; h],
            input: vec![0; i],
            delay_ms: 0,
            silent: false,
            force_exc: None,
            slave_id_data: DEFAULT_SLAVE_ID.to_vec(),
            dev_id: DEFAULT_DEV_ID.iter().map(|(i, s)| (*i, s.to_string())).collect(),
            ranges,
        }
    }

    pub fn new(unit: u8) -> Self {
        Self {
            unit,
            coils: vec![false; DEFAULT_SIZE],
            discrete: vec![false; DEFAULT_SIZE],
            holding: vec![0; DEFAULT_SIZE],
            input: vec![0; DEFAULT_SIZE],
            delay_ms: 0,
            silent: false,
            force_exc: None,
            slave_id_data: DEFAULT_SLAVE_ID.to_vec(),
            dev_id: DEFAULT_DEV_ID.iter().map(|(i, s)| (*i, s.to_string())).collect(),
            ranges: None,
        }
    }

    /// Настроить error simulator для устройства.
    pub fn with_behavior(mut self, delay_ms: u16, silent: bool, force_exc: Option<u8>) -> Self {
        self.delay_ms = delay_ms;
        self.silent = silent;
        self.force_exc = force_exc;
        self
    }

    /// PDU с учётом error simulator: молчание → None, force_exc → exception-ответ.
    pub fn reply_pdu(&mut self, pdu: &[u8]) -> Option<Vec<u8>> {
        if self.silent {
            return None;
        }
        if let Some(code) = self.force_exc {
            let func = pdu.first().copied().unwrap_or(0);
            return Some(vec![func | 0x80, code]);
        }
        Some(self.handle_pdu(pdu))
    }

    fn in_range(len: usize, addr: u16, qty: u16) -> std::result::Result<usize, ExceptionCode> {
        if qty == 0 {
            return Err(ExceptionCode::IllegalDataValue);
        }
        let a = addr as usize;
        let end = a + qty as usize;
        if end > len {
            return Err(ExceptionCode::IllegalDataAddress);
        }
        Ok(a)
    }

    /// Apply a request, returning either a response or an exception code.
    pub fn apply(&mut self, req: &Request) -> std::result::Result<Response, ExceptionCode> {
        match req {
            Request::ReadCoils { addr, qty } => {
                let a = Self::check_area(self.ranges.as_ref(), 0, self.coils.len(), *addr, *qty)?;
                Ok(Response::Bits(self.coils[a..a + *qty as usize].to_vec()))
            }
            Request::ReadDiscreteInputs { addr, qty } => {
                let a = Self::check_area(self.ranges.as_ref(), 1, self.discrete.len(), *addr, *qty)?;
                Ok(Response::Bits(self.discrete[a..a + *qty as usize].to_vec()))
            }
            Request::ReadHoldingRegisters { addr, qty } => {
                let a = Self::check_area(self.ranges.as_ref(), 2, self.holding.len(), *addr, *qty)?;
                Ok(Response::Registers(
                    self.holding[a..a + *qty as usize].to_vec(),
                ))
            }
            Request::ReadInputRegisters { addr, qty } => {
                let a = Self::check_area(self.ranges.as_ref(), 3, self.input.len(), *addr, *qty)?;
                Ok(Response::Registers(
                    self.input[a..a + *qty as usize].to_vec(),
                ))
            }
            Request::WriteSingleCoil { addr, on } => {
                let a = Self::check_area(self.ranges.as_ref(), 0, self.coils.len(), *addr, 1)?;
                Self::check_write(self.ranges.as_ref(), 0, *addr, 1)?;
                self.coils[a] = *on;
                Ok(Response::SingleCoil {
                    addr: *addr,
                    on: *on,
                })
            }
            Request::WriteSingleRegister { addr, value } => {
                let a = Self::check_area(self.ranges.as_ref(), 2, self.holding.len(), *addr, 1)?;
                Self::check_write(self.ranges.as_ref(), 2, *addr, 1)?;
                self.holding[a] = *value;
                Ok(Response::SingleRegister {
                    addr: *addr,
                    value: *value,
                })
            }
            Request::WriteMultipleCoils { addr, values } => {
                let a = Self::check_area(self.ranges.as_ref(), 0, self.coils.len(), *addr, values.len() as u16)?;
                Self::check_write(self.ranges.as_ref(), 0, *addr, values.len() as u16)?;
                self.coils[a..a + values.len()].copy_from_slice(values);
                Ok(Response::Written {
                    addr: *addr,
                    qty: values.len() as u16,
                })
            }
            Request::WriteMultipleRegisters { addr, values } => {
                let a = Self::check_area(self.ranges.as_ref(), 2, self.holding.len(), *addr, values.len() as u16)?;
                Self::check_write(self.ranges.as_ref(), 2, *addr, values.len() as u16)?;
                self.holding[a..a + values.len()].copy_from_slice(values);
                Ok(Response::Written {
                    addr: *addr,
                    qty: values.len() as u16,
                })
            }
            Request::MaskWriteRegister {
                addr,
                and_mask,
                or_mask,
            } => {
                let a = Self::check_area(self.ranges.as_ref(), 2, self.holding.len(), *addr, 1)?;
                Self::check_write(self.ranges.as_ref(), 2, *addr, 1)?;
                let cur = self.holding[a];
                self.holding[a] = (cur & and_mask) | (or_mask & !and_mask);
                Ok(Response::MaskWritten {
                    addr: *addr,
                    and_mask: *and_mask,
                    or_mask: *or_mask,
                })
            }
            Request::ReadWriteMultipleRegisters {
                read_addr,
                read_qty,
                write_addr,
                write_values,
            } => {
                let wa = Self::check_area(
                    self.ranges.as_ref(),
                    2,
                    self.holding.len(),
                    *write_addr,
                    write_values.len() as u16,
                )?;
                Self::check_write(self.ranges.as_ref(), 2, *write_addr, write_values.len() as u16)?;
                self.holding[wa..wa + write_values.len()].copy_from_slice(write_values);
                let ra = Self::check_area(self.ranges.as_ref(), 2, self.holding.len(), *read_addr, *read_qty)?;
                Ok(Response::Registers(
                    self.holding[ra..ra + *read_qty as usize].to_vec(),
                ))
            }
            Request::ReportSlaveId => Ok(Response::ReportSlaveId {
                data: self.slave_id_data.clone(),
            }),
            Request::ReadDeviceIdentification { object_id, .. } => {
                // отдаём объекты с запрошенного id и дальше (простая страничная
                // выдача: more_follows никогда не ставится)
                let objects: Vec<(u8, Vec<u8>)> = self
                    .dev_id
                    .iter()
                    .filter(|(id, _)| *id >= *object_id)
                    .map(|(id, s)| (*id, s.as_bytes().to_vec()))
                    .collect();
                Ok(Response::DeviceIdentification {
                    conformity: 0x01,
                    more_follows: false,
                    next_object: 0,
                    objects,
                })
            }
        }
    }

    /// Handle a raw PDU, returning a raw response PDU (exceptions encoded).
    pub fn handle_pdu(&mut self, pdu: &[u8]) -> Vec<u8> {
        match decode_request(pdu) {
            Ok(req) => {
                let func = req.func();
                match self.apply(&req) {
                    Ok(resp) => encode_response(func, &resp),
                    Err(ex) => vec![func | 0x80, ex as u8],
                }
            }
            Err(_) => {
                let func = pdu.first().copied().unwrap_or(0);
                vec![func | 0x80, ExceptionCode::IllegalFunction as u8]
            }
        }
    }

    /// Handle a full Modbus/TCP frame, returning a response frame.
    pub fn handle_mbap(&mut self, frame: &mbap::MbapFrame) -> ProtoResult<mbap::MbapFrame> {
        let pdu = self.handle_pdu(&frame.pdu);
        Ok(mbap::MbapFrame {
            transaction: frame.transaction,
            unit: frame.unit,
            pdu,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn error_simulator_reply_pdu() {
        let mut sim = Sim::new(1);
        let pdu = mb_proto::pdu::Request::ReadHoldingRegisters { addr: 0, qty: 1 }.encode();
        sim.force_exc = Some(2);
        assert_eq!(sim.reply_pdu(&pdu), Some(vec![0x83, 0x02]));
        sim.force_exc = None;
        sim.silent = true;
        assert_eq!(sim.reply_pdu(&pdu), None);
        sim.silent = false;
        let ok = sim.reply_pdu(&pdu).expect("нормальный ответ");
        assert_eq!(ok[0], 0x03);
    }

    use mb_proto::pdu::{decode_response, Request};

    #[test]
    fn write_then_read_roundtrip() {
        let mut sim = Sim::new(1);
        sim.apply(&Request::WriteMultipleRegisters {
            addr: 10,
            values: vec![111, 222, 333],
        })
        .unwrap();
        let r = sim
            .apply(&Request::ReadHoldingRegisters { addr: 10, qty: 3 })
            .unwrap();
        assert_eq!(r, Response::Registers(vec![111, 222, 333]));
    }

    #[test]
    fn out_of_range_is_exception() {
        let mut sim = Sim::new(1);
        let e = sim
            .apply(&Request::ReadHoldingRegisters {
                addr: 65535,
                qty: 10,
            })
            .unwrap_err();
        assert_eq!(e, ExceptionCode::IllegalDataAddress);
    }

    #[test]
    fn handle_pdu_roundtrip() {
        let mut sim = Sim::new(1);
        sim.holding[0] = 0xBEEF;
        let req = Request::ReadHoldingRegisters { addr: 0, qty: 1 }.encode();
        let resp = sim.handle_pdu(&req);
        assert_eq!(
            decode_response(&resp).unwrap(),
            Response::Registers(vec![0xBEEF])
        );
    }

    #[test]
    fn mask_write_register() {
        let mut sim = Sim::new(1);
        sim.holding[5] = 0x0012;
        // AND 0x00F2, OR 0x0025 -> (0x0012 & 0x00F2) | (0x0025 & !0x00F2) = 0x0012|0x0005 = 0x0017
        sim.apply(&Request::MaskWriteRegister {
            addr: 5,
            and_mask: 0x00F2,
            or_mask: 0x0025,
        })
        .unwrap();
        assert_eq!(sim.holding[5], 0x0017);
    }
}

#[cfg(test)]
mod bank_tests {
    use super::*;
    use mb_proto::pdu::Request;

    #[test]
    fn two_units_have_independent_data() {
        let mut b = SimBank::new();
        b.add_unit(1, DataSizes::uniform(16));
        b.add_unit(2, DataSizes::uniform(16));
        // unit 1: holding[0] = 111
        let w1 = b.apply(1, &Request::WriteSingleRegister { addr: 0, value: 111 }).unwrap().unwrap();
        let _ = w1;
        // unit 2: holding[0] = 222
        let _ = b.apply(2, &Request::WriteSingleRegister { addr: 0, value: 222 }).unwrap().unwrap();
        let r1 = b.apply(1, &Request::ReadHoldingRegisters { addr: 0, qty: 1 }).unwrap().unwrap();
        let r2 = b.apply(2, &Request::ReadHoldingRegisters { addr: 0, qty: 1 }).unwrap().unwrap();
        match (r1, r2) {
            (Response::Registers(a), Response::Registers(c)) => {
                assert_eq!(a, vec![111], "unit 1 хранит своё");
                assert_eq!(c, vec![222], "unit 2 хранит своё");
            }
            _ => panic!("ожидались регистры"),
        }
    }

    #[test]
    fn unknown_unit_is_silent() {
        let mut b = SimBank::new();
        b.add_unit(7, DataSizes::uniform(8));
        assert!(b.handle_pdu(9, &[0x03, 0x00, 0x00, 0x00, 0x01]).is_none(), "нет устройства — нет ответа");
        assert!(b.handle_pdu(7, &[0x03, 0x00, 0x00, 0x00, 0x01]).is_some());
    }

    #[test]
    fn address_range_is_enforced() {
        let mut b = SimBank::new();
        b.add_unit(1, DataSizes::uniform(10));
        // адрес 0..=9 валиден, 10 — вне диапазона
        assert!(b.apply(1, &Request::ReadHoldingRegisters { addr: 9, qty: 1 }).unwrap().is_ok());
        let err = b.apply(1, &Request::ReadHoldingRegisters { addr: 10, qty: 1 }).unwrap();
        assert!(matches!(err, Err(ExceptionCode::IllegalDataAddress)));
        // и частичный выход за границу тоже
        let err2 = b.apply(1, &Request::ReadHoldingRegisters { addr: 5, qty: 10 }).unwrap();
        assert!(matches!(err2, Err(ExceptionCode::IllegalDataAddress)));
    }

    #[test]
    fn per_area_sizes_are_independent() {
        let sizes = DataSizes { coils: 4, discrete: 8, holding: 100, input: 2 };
        let mut b = SimBank::new();
        b.add_unit(3, sizes);
        assert!(b.apply(3, &Request::ReadHoldingRegisters { addr: 99, qty: 1 }).unwrap().is_ok());
        assert!(matches!(
            b.apply(3, &Request::ReadHoldingRegisters { addr: 100, qty: 1 }).unwrap(),
            Err(ExceptionCode::IllegalDataAddress)
        ));
        assert!(matches!(
            b.apply(3, &Request::ReadInputRegisters { addr: 2, qty: 1 }).unwrap(),
            Err(ExceptionCode::IllegalDataAddress)
        ));
        assert!(b.apply(3, &Request::ReadCoils { addr: 3, qty: 1 }).unwrap().is_ok());
    }

    #[test]
    fn reports_slave_id() {
        let mut sim = Sim::new(5);
        let resp = sim.apply(&Request::ReportSlaveId).unwrap();
        match resp {
            Response::ReportSlaveId { data } => assert_eq!(data, vec![0x41, 0xFF, 0x10, 0x02]),
            other => panic!("wrong response: {other:?}"),
        }
        // error simulator действует и на идентификацию (молчание на уровне PDU)
        sim.silent = true;
        assert!(sim.reply_pdu(&Request::ReportSlaveId.encode()).is_none());
    }

    #[test]
    fn serves_device_identification() {
        let mut sim = Sim::new(1);
        let resp = sim
            .apply(&Request::ReadDeviceIdentification { read_code: 1, object_id: 0 })
            .unwrap();
        match resp {
            Response::DeviceIdentification { objects, more_follows, .. } => {
                assert_eq!(
                    objects,
                    vec![
                        (0x00, b"Acme".to_vec()),
                        (0x01, b"EM-100".to_vec()),
                        (0x02, b"2.01".to_vec()),
                    ]
                );
                assert!(!more_follows);
            }
            other => panic!("wrong response: {other:?}"),
        }
        // объекты с запрошенного id и дальше
        let resp = sim
            .apply(&Request::ReadDeviceIdentification { read_code: 1, object_id: 1 })
            .unwrap();
        match resp {
            Response::DeviceIdentification { objects, .. } => {
                assert_eq!(objects, vec![(0x01, b"EM-100".to_vec()), (0x02, b"2.01".to_vec())])
            }
            other => panic!("wrong response: {other:?}"),
        }
    }
}

    #[test]
    fn area_ranges_limit_reads_and_writes() {
        // П. 8: слейв с разметкой — FC3 валиден только в диапазонах, запись
        // разрешена только в RW; input всегда только чтение.
        let mut b = SimBank::new();
        b.add_unit_layout(5, DataSizes::uniform(50), AreaRanges {
            coils: vec![],
            discrete: vec![],
            holding: vec![
                RangeSpec { start: 34, qty: 56, writable: true },   // 34-89
                RangeSpec { start: 105, qty: 107, writable: true }, // 105-211
            ],
            input: vec![RangeSpec { start: 12, qty: 34, writable: false }],
        });
        // Чтение внутри RW-диапазона — ок; в дырке 90-104 — exception 02.
        assert!(b.apply(5, &Request::ReadHoldingRegisters { addr: 34, qty: 10 }).unwrap().is_ok());
        assert!(matches!(
            b.apply(5, &Request::ReadHoldingRegisters { addr: 90, qty: 4 }).unwrap(),
            Err(ExceptionCode::IllegalDataAddress)
        ));
        // Запись в RW-диапазон — ок; во вне — exception 02.
        assert!(b.apply(5, &Request::WriteSingleRegister { addr: 40, value: 7 }).unwrap().is_ok());
        assert!(matches!(
            b.apply(5, &Request::WriteSingleRegister { addr: 250, value: 1 }).unwrap(),
            Err(ExceptionCode::IllegalDataAddress)
        ));
        // FC4 внутри своего диапазона читается, снаружи — exception.
        assert!(b.apply(5, &Request::ReadInputRegisters { addr: 12, qty: 4 }).unwrap().is_ok());
        assert!(matches!(
            b.apply(5, &Request::ReadInputRegisters { addr: 50, qty: 1 }).unwrap(),
            Err(ExceptionCode::IllegalDataAddress)
        ));
        // Массив дорастает до конца дальнего диапазона области (50 → 212),
        // но не до 65536; input — до max(50, 46) = 50.
        let sim = b.get(5).unwrap();
        assert_eq!(sim.holding.len(), 212);
        assert_eq!(sim.input.len(), 50);
        // Без разметки — прежнее поведение: вся область, запись всюду.
        let mut b2 = SimBank::new();
        b2.add_unit(1, DataSizes::uniform(100));
        assert!(b2.apply(1, &Request::WriteSingleRegister { addr: 99, value: 1 }).unwrap().is_ok());
    }
