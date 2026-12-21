//! Minimal blocking Modbus servers for the simulator (std only).
//!
//! * [`serve`] — Modbus/TCP (MBAP framing).
//! * [`serve_rtu`] — Modbus RTU framing tunnelled over TCP (exercises the same
//!   RTU code path as a real serial port).
//! * [`serve_serial`] — Modbus RTU on a **physical serial port** (COM / ttyUSB
//!   via a USB-RS485 adapter): same RTU framing, resync on line garbage.
//!
//! Both servers are stoppable: [`SimServer::stop`] stops accepting new
//! connections and force-closes the live ones, freeing the bound port. A
//! client counter is kept for embedding UIs (the mbSCADA slave panel).

use crate::Sim;
use mb_proto::{mbap, rtu};
use std::io::{Read, Write};
use std::net::{Shutdown, SocketAddr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::collections::VecDeque;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// A running simulator: its bound address and shared device state.
pub struct SimServer {
    pub addr: SocketAddr,
    pub sim: Arc<Mutex<Sim>>,
    stop: Arc<AtomicBool>,
    clients: Arc<AtomicUsize>,
    /// Live client streams, force-closed by [`SimServer::stop`].
    streams: Arc<Mutex<Vec<TcpStream>>>,
}

impl SimServer {
    /// Stop accepting and drop all live client connections. The bound port
    /// is released shortly after (accept loop polls every 50 ms).
    pub fn stop(&self) {
        self.stop.store(true, Ordering::SeqCst);
        if let Ok(mut v) = self.streams.lock() {
            for s in v.drain(..) {
                let _ = s.shutdown(Shutdown::Both);
            }
        }
    }

    pub fn stopped(&self) -> bool {
        self.stop.load(Ordering::Relaxed)
    }

    /// Number of client connections currently served.
    pub fn clients(&self) -> usize {
        self.clients.load(Ordering::Relaxed)
    }
}

/// Decrements the client counter when a connection thread exits.
struct ClientGuard(Arc<AtomicUsize>);

impl Drop for ClientGuard {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::Relaxed);
    }
}

fn accept_loop(
    listener: TcpListener,
    sim: Arc<Mutex<Sim>>,
    rtu_mode: bool,
    stop: Arc<AtomicBool>,
    clients: Arc<AtomicUsize>,
    streams: Arc<Mutex<Vec<TcpStream>>>,
) {
    thread::spawn(move || {
        let _ = listener.set_nonblocking(true);
        while !stop.load(Ordering::Relaxed) {
            match listener.accept() {
                Ok((s, _)) => {
                    if stop.load(Ordering::Relaxed) {
                        break;
                    }
                    if let Ok(cloned) = s.try_clone() {
                        if let Ok(mut v) = streams.lock() {
                            v.push(cloned);
                        }
                    }
                    let _ = s.set_nonblocking(true);
                    let _ = s.set_nodelay(true);
                    clients.fetch_add(1, Ordering::Relaxed);
                    let guard = ClientGuard(Arc::clone(&clients));
                    let stop2 = Arc::clone(&stop);
                    let sim2 = Arc::clone(&sim);
                    thread::spawn(move || {
                        let _guard = guard;
                        let _ = serve_conn(s, sim2, rtu_mode, stop2);
                    });
                }
                Err(ref e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                    thread::sleep(Duration::from_millis(50));
                }
                Err(_) => break,
            }
        }
    });
}

/// Modbus/TCP (MBAP) server on `addr`.
pub fn serve(sim: Sim, addr: &str) -> std::io::Result<SimServer> {
    server(sim, addr, false)
}

/// RTU-over-TCP server on `addr`.
pub fn serve_rtu(sim: Sim, addr: &str) -> std::io::Result<SimServer> {
    server(sim, addr, true)
}

fn server(sim: Sim, addr: &str, rtu_mode: bool) -> std::io::Result<SimServer> {
    let listener = TcpListener::bind(addr)?;
    let local = listener.local_addr()?;
    let shared = Arc::new(Mutex::new(sim));
    let stop = Arc::new(AtomicBool::new(false));
    let clients = Arc::new(AtomicUsize::new(0));
    let streams: Arc<Mutex<Vec<TcpStream>>> = Arc::new(Mutex::new(Vec::new()));
    accept_loop(
        listener,
        Arc::clone(&shared),
        rtu_mode,
        Arc::clone(&stop),
        Arc::clone(&clients),
        Arc::clone(&streams),
    );
    Ok(SimServer {
        addr: local,
        sim: shared,
        stop,
        clients,
        streams,
    })
}

pub fn spawn_tcp(addr: &str, unit: u8) -> std::io::Result<SimServer> {
    serve(Sim::new(unit), addr)
}

/// Serve one non-blocking client connection until it disconnects or the
/// server is stopped. Frames are parsed incrementally from a byte buffer,
/// so partial reads never corrupt the stream.
fn serve_conn(
    mut stream: TcpStream,
    sim: Arc<Mutex<Sim>>,
    rtu_mode: bool,
    stop: Arc<AtomicBool>,
) -> std::io::Result<()> {
    // Блокирующий сокет + короткий read-timeout вместо nonblocking + sleep(20ms):
    // раньше каждый запрос мог ждать лишние 20 мс (аудит v1.24, RTT 11–19 мс).
    let _ = stream.set_nonblocking(false);
    let _ = stream.set_read_timeout(Some(Duration::from_millis(100)));
    let _ = stream.set_nodelay(true);
    let mut buf: Vec<u8> = Vec::new();
    let mut tmp = [0u8; 2048];
    loop {
        if stop.load(Ordering::Relaxed) {
            return Ok(());
        }
        match stream.read(&mut tmp) {
            Ok(0) => return Ok(()), // peer closed
            Ok(n) => buf.extend_from_slice(&tmp[..n]),
            Err(ref e)
                if e.kind() == std::io::ErrorKind::WouldBlock
                    || e.kind() == std::io::ErrorKind::TimedOut =>
            {
                continue; // таймаут — только проверить stop
            }
            Err(_) => return Ok(()),
        }
        // Serve every complete frame the buffer holds.
        loop {
            let need = match if rtu_mode {
                rtu_frame_len(&buf)
            } else {
                mbap_frame_len(&buf)
            } {
                Some(n) => n,
                None => return Ok(()), // malformed — drop the connection
            };
            if buf.len() < need {
                break; // incomplete frame, read more
            }
            let frame: Vec<u8> = buf.drain(..need).collect();
            if stop.load(Ordering::Relaxed) {
                return Ok(());
            }
            let reply = {
                let mut s = match sim.lock() {
                    Ok(g) => g,
                    Err(_) => return Ok(()),
                };
                handle_frame(&mut s, &frame, rtu_mode)
            };
            match reply {
                Some(out) => {
                    if stream.write_all(&out).is_err() {
                        return Ok(());
                    }
                    let _ = stream.flush();
                }
                None => return Ok(()), // malformed — drop the connection
            }
        }
        if buf.len() > 65536 {
            return Ok(()); // runaway buffer guard
        }
    }
}

fn handle_frame(sim: &mut Sim, frame: &[u8], rtu_mode: bool) -> Option<Vec<u8>> {
    if rtu_mode {
        let (unit, pdu) = rtu::parse(frame).ok()?;
        // Error simulator (отзыв v1.13): молчание и принудительный exception.
        let resp = sim.reply_pdu(&pdu)?;
        Some(rtu::encode(unit, &resp))
    } else {
        let parsed = mbap::parse(frame).ok()?;
        if sim.silent {
            return None;
        }
        if let Some(code) = sim.force_exc {
            let func = parsed.pdu.first().copied().unwrap_or(0);
            let ex = mbap::MbapFrame {
                transaction: parsed.transaction,
                unit: parsed.unit,
                pdu: vec![func | 0x80, code],
            };
            return Some(ex.encode());
        }
        let out = sim.handle_mbap(&parsed).ok()?;
        Some(out.encode())
    }
}

/// Total MBAP frame length (None = header malformed, Some(n) = need n bytes).
fn mbap_frame_len(buf: &[u8]) -> Option<usize> {
    if buf.len() < 6 {
        return Some(6);
    }
    mbap::frame_len(&buf[..6]).ok()
}

/// Total RTU frame length (None = malformed, Some(n) = need n bytes).
/// Mirrors the frame shapes accepted by `read_rtu_request`.
fn rtu_frame_len(buf: &[u8]) -> Option<usize> {
    if buf.len() < 2 {
        return Some(2);
    }
    let fixed = match buf[1] {
        1 | 2 | 3 | 4 | 5 | 6 => 6, // addr + func + 4
        22 => 8,                    // addr + func + 6
        15 | 16 => {
            if buf.len() < 7 {
                return Some(7);
            }
            7 + buf[6] as usize // + byte count + data
        }
        23 => {
            if buf.len() < 11 {
                return Some(11);
            }
            11 + buf[10] as usize
        }
        _ => return None,
    };
    Some(fixed + 2) // CRC16
}

// ------------------------------------------------------------ serial RTU --

/// Serial line settings for a physical RTU slave (USB-RS485 adapter, COM port).
#[derive(Debug, Clone)]
pub struct SerialParams {
    /// OS port name: `COM3`, `/dev/ttyUSB0`, `/dev/ttyS0`…
    pub port: String,
    /// Baud rate (9600 is the Modbus default).
    pub baud: u32,
    /// Parity: 'N' | 'E' | 'O'.
    pub parity: char,
    /// Data bits: 7 | 8.
    pub data_bits: u8,
    /// Stop bits: 1 | 2.
    pub stop_bits: u8,
}

impl Default for SerialParams {
    fn default() -> Self {
        Self {
            port: String::new(),
            baud: 9600,
            parity: 'E',
            data_bits: 8,
            stop_bits: 1,
        }
    }
}

/// A running serial-RTU slave. The read loop wakes at least every 20 ms, so
/// [`SerialServer::stop`] takes effect promptly and the OS port is released.
pub struct SerialServer {
    stop: Arc<AtomicBool>,
    /// Human-readable line description, e.g. `COM3 @ 9600 8E1` (status line).
    pub desc: String,
}

impl SerialServer {
    /// Stop the serving loop; the port handle is dropped shortly after.
    pub fn stop(&self) {
        self.stop.store(true, Ordering::SeqCst);
    }

    pub fn stopped(&self) -> bool {
        self.stop.load(Ordering::Relaxed)
    }
}

fn parity_of(c: char) -> serialport::Parity {
    match c {
        'E' => serialport::Parity::Even,
        'O' => serialport::Parity::Odd,
        _ => serialport::Parity::None,
    }
}

fn data_bits_of(n: u8) -> serialport::DataBits {
    match n {
        5 => serialport::DataBits::Five,
        6 => serialport::DataBits::Six,
        7 => serialport::DataBits::Seven,
        _ => serialport::DataBits::Eight,
    }
}

fn stop_bits_of(n: u8) -> serialport::StopBits {
    match n {
        2 => serialport::StopBits::Two,
        _ => serialport::StopBits::One,
    }
}

fn open_serial(p: &SerialParams) -> std::io::Result<Box<dyn serialport::SerialPort>> {
    serialport::new(&p.port, p.baud)
        .data_bits(data_bits_of(p.data_bits))
        .parity(parity_of(p.parity))
        .stop_bits(stop_bits_of(p.stop_bits))
        .timeout(Duration::from_millis(20))
        .open()
        .map_err(|e| std::io::Error::other(serial_open_error(&e, &p.port)))
}

/// Human-readable serial open failure (port busy / missing / wrong params).
/// Same shape as mb-engine's `serial_open_error` — the app shows this text
/// verbatim in the slave panel footer.
fn serial_open_error(e: &serialport::Error, port: &str) -> String {
    let hint = match &e.kind {
        serialport::ErrorKind::Io(std::io::ErrorKind::PermissionDenied) => {
            "порт занят другой программой — закройте её и нажмите ⟳ Обновить"
        }
        serialport::ErrorKind::NoDevice
        | serialport::ErrorKind::Io(std::io::ErrorKind::NotFound) => {
            "порт не найден — подключите адаптер и нажмите ⟳ Обновить"
        }
        serialport::ErrorKind::InvalidInput => "неверные параметры линии для этого порта",
        _ => "",
    };
    let base = format!("COM-порт {port} открыть не удалось: {e}");
    if hint.is_empty() {
        base
    } else {
        format!("{base} ({hint})")
    }
}

/// Serve Modbus RTU on a physical serial port (USB-RS485 / COM / ttyUSB).
///
/// Framing is byte-count based (same shapes as RTU-over-TCP) with a silence
/// resync: a buffer that stays incomplete for >300 ms, a frame with a bad CRC
/// or an unknown function byte never wedges the loop — the line keeps working.
/// The device answers any unit address, like the TCP variants.
pub fn serve_serial(sim: Sim, p: &SerialParams) -> std::io::Result<SerialServer> {
    serve_serial_shared(Arc::new(Mutex::new(sim)), p)
}

/// Like [`serve_serial`], but the device state is shared with the caller
/// (the mbSCADA slave panel edits registers while masters poll the line).
pub fn serve_serial_shared(
    sim: Arc<Mutex<Sim>>,
    p: &SerialParams,
) -> std::io::Result<SerialServer> {
    serve_serial_shared_monitored(sim, p, None)
}

/// Physical serial line with exchange monitoring (`Some(log)`).
/// Что обслуживает serial-линию: одиночный `Sim` или `SimBank` с несколькими
/// slave ID (отзыв v1.13: 6 устройств на одной шине RS-485).
pub trait LineBackend: Send {
    /// RTU-кадр → (ответ или `None` — молчать, задержка ответа в мс).
    fn reply_rtu(&mut self, frame: &[u8]) -> (Option<Vec<u8>>, u16);
}

impl LineBackend for Sim {
    fn reply_rtu(&mut self, frame: &[u8]) -> (Option<Vec<u8>>, u16) {
        let delay = self.delay_ms;
        let out = rtu::parse(frame)
            .ok()
            .and_then(|(unit, pdu)| self.reply_pdu(&pdu).map(|r| rtu::encode(unit, &r)));
        (out, delay)
    }
}

impl LineBackend for crate::SimBank {
    fn reply_rtu(&mut self, frame: &[u8]) -> (Option<Vec<u8>>, u16) {
        let Ok((unit, pdu)) = rtu::parse(frame) else {
            return (None, 0);
        };
        let delay = self.delay_of(unit);
        (self.handle_pdu(unit, &pdu).map(|r| rtu::encode(unit, &r)), delay)
    }
}

/// Serial-линия с несколькими slave-устройствами (SimBank) — отзыв v1.13.
pub fn serve_serial_bank_monitored(
    bank: Arc<Mutex<crate::SimBank>>,
    p: &SerialParams,
    log: Option<SimLog>,
) -> std::io::Result<SerialServer> {
    let port = open_serial(p)?; // fail fast: busy / missing port
    let stop = Arc::new(AtomicBool::new(false));
    let desc = format!(
        "{} @ {} {}{}{}",
        p.port, p.baud, p.data_bits, p.parity, p.stop_bits
    );
    let stop2 = Arc::clone(&stop);
    thread::spawn(move || serial_loop(port, bank, stop2, log));
    Ok(SerialServer { stop, desc })
}

pub fn serve_serial_shared_monitored(
    sim: Arc<Mutex<Sim>>,
    p: &SerialParams,
    log: Option<SimLog>,
) -> std::io::Result<SerialServer> {
    let port = open_serial(p)?; // fail fast: busy / missing port
    let stop = Arc::new(AtomicBool::new(false));
    let desc = format!(
        "{} @ {} {}{}{}",
        p.port, p.baud, p.data_bits, p.parity, p.stop_bits
    );
    let stop2 = Arc::clone(&stop);
    thread::spawn(move || serial_loop(port, sim, stop2, log));
    Ok(SerialServer { stop, desc })
}

fn serial_loop<T: LineBackend + 'static>(
    mut port: Box<dyn serialport::SerialPort>,
    target: Arc<Mutex<T>>,
    stop: Arc<AtomicBool>,
    log: Option<SimLog>,
) {
    let mut buf: Vec<u8> = Vec::new();
    let mut tmp = [0u8; 512];
    let mut first_byte: Option<Instant> = None;
    // Last response we wrote; on 2-wire RS-485 the adapter may hear it back.
    let mut last_tx: Vec<u8> = Vec::new();
    while !stop.load(Ordering::Relaxed) {
        match port.read(&mut tmp) {
            Ok(0) => {}
            Ok(n) => {
                if buf.is_empty() {
                    first_byte = Some(Instant::now());
                }
                buf.extend_from_slice(&tmp[..n]);
            }
            Err(ref e)
                if e.kind() == std::io::ErrorKind::TimedOut
                    || e.kind() == std::io::ErrorKind::WouldBlock => {}
            Err(_) => break, // adapter unplugged / port error — leave the loop
        }
        // Silence resync: an incomplete frame older than 300 ms is garbage.
        if !buf.is_empty() {
            match first_byte {
                Some(t0) if t0.elapsed() > Duration::from_millis(300) => {
                    // Сырой монитор (отзыв v1.13): «абсолютно всё, что летает в порт» —
                    // мусор линии тоже виден (hex, до 24 байт).
                    {
                        let mut hex = String::new();
                        for b in buf.iter().take(24) {
                            hex.push_str(&format!("{b:02X} "));
                        }
                        log_push(
                            &log,
                            "RX",
                            None,
                            None,
                            false,
                            format!("мусор {} байт: {}", buf.len(), hex.trim_end()),
                        );
                    }
                    buf.clear();
                    first_byte = None;
                    continue;
                }
                None => first_byte = Some(Instant::now()),
                _ => {}
            }
        }
        // Drop an echo of our own response before parsing (see strip_own_echo).
        strip_own_echo(&mut buf, &last_tx);
        let mut replies: Vec<Vec<u8>> = Vec::new();
        let mut delay_ms = 0u16;
        {
            let mut s = match target.lock() {
                Ok(g) => g,
                Err(_) => break,
            };
            process_serial_buf(&mut *s, &mut buf, &mut replies, log.as_ref(), &mut delay_ms);
        }
        if buf.is_empty() {
            first_byte = None;
        }
        if !replies.is_empty() && delay_ms > 0 {
            thread::sleep(Duration::from_millis(delay_ms as u64));
        }
        for out in replies {
            if port.write_all(&out).is_err() {
                break;
            }
            let _ = port.flush();
            last_tx = out;
        }
    }
}

/// Drop a leading echo of our own last response (2-wire RS-485 adapters may
/// loop TX back to RX, so the slave hears the reply it just wrote). The echo
/// is byte-identical to what we sent, hence the exact prefix match; at most
/// one copy is removed so a real request that happens to look like the reply
/// is never eaten. Anything else goes through the CRC resync as before.
fn strip_own_echo(buf: &mut Vec<u8>, last_tx: &[u8]) {
    if !last_tx.is_empty() && buf.starts_with(last_tx) {
        buf.drain(..last_tx.len());
    }
}

/// Serve every complete RTU frame buffered so far, pushing raw reply frames.
/// Resync is byte-wise: a candidate frame whose CRC does not verify is dropped
/// one byte in, so garbage before a valid frame never blocks it; the same
/// applies to unknown function bytes. Incomplete input stays for the next read
/// (and the 300 ms silence guard clears it if the master died mid-frame).
fn process_serial_buf<T: LineBackend>(
    target: &mut T,
    buf: &mut Vec<u8>,
    replies: &mut Vec<Vec<u8>>,
    log: Option<&SimLog>,
    delay_out: &mut u16,
) {
    loop {
        if buf.is_empty() {
            return;
        }
        match rtu_frame_len(buf) {
            Some(need) if buf.len() >= need => {
                // Validate the candidate BEFORE draining: a wrong unit byte in
                // front of a valid frame shifts the boundaries, and only a CRC
                // check can tell where the real frame starts.
                if rtu::parse(&buf[..need]).is_ok() {
                    let frame: Vec<u8> = buf.drain(..need).collect();
                    let (runit, rpdu) = match rtu::parse(&frame) {
                        Ok((u, p)) => (Some(u), Some(p)),
                        Err(_) => (None, None),
                    };
                    if let (Some(u), Some(p)) = (runit, rpdu.as_deref()) {
                        let (func, _ok, text) = pdu_desc(p);
                        log_push_hex(
                            &log.map(|l| Arc::clone(l)),
                            "RX",
                            func,
                            Some(u),
                            true,
                            text,
                            &hex_of(&frame),
                        );
                    }
                    let (rep, d) = target.reply_rtu(&frame);
                    if let Some(out) = rep {
                        if d > *delay_out {
                            *delay_out = d;
                        }
                        let txp = rtu::parse(&out).ok().map(|(_, p)| p);
                        match txp {
                            Some(p) => {
                                let (func, ok, text) = pdu_desc(&p);
                                log_push_hex(
                                    &log.map(|l| Arc::clone(l)),
                                    "TX",
                                    func,
                                    runit,
                                    ok,
                                    text,
                                    &hex_of(&out),
                                );
                            }
                            None => log_push_hex(
                                &log.map(|l| Arc::clone(l)),
                                "TX",
                                None,
                                runit,
                                false,
                                "ответ не разобран".into(),
                                &hex_of(&out),
                            ),
                        }
                        replies.push(out);
                    } else if let Some(u) = runit {
                        // Молчание по error simulator (silent) — видно в мониторе.
                        log_push(&log.map(|l| Arc::clone(l)), "TX", None, Some(u), false, "молчание (error simulator)".into());
                    }
                } else {
                    buf.drain(..1); // bad CRC — skip one byte and rescan
                }
            }
            Some(_) => return, // incomplete frame — wait for more bytes
            None => {
                buf.drain(..1); // unknown function byte — skip and rescan
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mb_proto::pdu::{decode_response, Request, Response};

    #[test]
    fn tcp_roundtrip_clients_and_stop() {
        let server = serve(Sim::new(1), "127.0.0.1:0").expect("bind");
        let mut s = TcpStream::connect(server.addr).expect("connect");
        let req = Request::ReadHoldingRegisters { addr: 0, qty: 1 }.encode();
        let frame = mbap::MbapFrame {
            transaction: 7,
            unit: 1,
            pdu: req,
        }
        .encode();
        s.write_all(&frame).unwrap();
        s.flush().unwrap();
        thread::sleep(Duration::from_millis(150));
        assert_eq!(server.clients(), 1, "client counted");
        let mut head = vec![0u8; 6];
        s.read_exact(&mut head).unwrap();
        let total = mbap::frame_len(&head).unwrap();
        let mut rest = vec![0u8; total - 6];
        s.read_exact(&mut rest).unwrap();
        head.extend_from_slice(&rest);
        let f = mbap::parse(&head).unwrap();
        assert_eq!(
            decode_response(&f.pdu).unwrap(),
            Response::Registers(vec![0])
        );

        // stop() closes the client and frees the server
        server.stop();
        thread::sleep(Duration::from_millis(150));
        assert!(server.stopped());
        assert_eq!(server.clients(), 0, "client threads exited");
        let mut tmp = [0u8; 1];
        assert!(
            matches!(s.read(&mut tmp), Ok(0) | Err(_)),
            "client stream closed by stop()"
        );
    }


    #[test]
    fn monitored_bank_logs_rx_tx() {
        let mut bank = crate::SimBank::new();
        bank.add_unit(1, crate::DataSizes::uniform(16));
        bank.get_mut(1).unwrap().holding[0] = 77;
        let log = new_sim_log();
        let server = serve_bank_monitored(bank, "127.0.0.1:0", Some(Arc::clone(&log))).expect("bind");
        let mut s = TcpStream::connect(server.addr).expect("connect");
        let _ = s.set_read_timeout(Some(Duration::from_millis(400)));

        let pdu = Request::ReadHoldingRegisters { addr: 0, qty: 1 }.encode();
        let frame = mbap::MbapFrame { transaction: 1, unit: 1, pdu }.encode();
        s.write_all(&frame).unwrap();
        s.flush().unwrap();
        let mut head = vec![0u8; 6];
        s.read_exact(&mut head).unwrap();
        let total = mbap::frame_len(&head).unwrap();
        let mut rest = vec![0u8; total - 6];
        s.read_exact(&mut rest).unwrap();

        thread::sleep(Duration::from_millis(80));
        let g = log.lock().unwrap();
        assert!(g.len() >= 2, "RX и TX записаны: {}", g.len());
        let rx = g.iter().find(|e| e.dir == "RX").expect("RX есть");
        assert_eq!(rx.func, Some(3));
        assert_eq!(rx.unit, Some(1));
        assert_eq!(rx.text, "FC3 addr=0 qty=1");
        let tx = g.iter().find(|e| e.dir == "TX").expect("TX есть");
        assert_eq!(tx.func, Some(3));
        assert_eq!(tx.unit, Some(1));
        assert!(tx.ok);
        server.stop();
    }

    #[test]
    fn monitored_bank_logs_exception_and_silence() {
        let mut bank = crate::SimBank::new();
        bank.add_unit(1, crate::DataSizes::uniform(4)); // диапазон 0..3
        let log = new_sim_log();
        let server = serve_bank_rtu_monitored(bank, "127.0.0.1:0", Some(Arc::clone(&log))).expect("bind");
        let mut s = TcpStream::connect(server.addr).expect("connect");
        let _ = s.set_read_timeout(Some(Duration::from_millis(400)));

        // exception 02: адрес вне диапазона
        let pdu = Request::ReadHoldingRegisters { addr: 20, qty: 1 }.encode();
        let frame = rtu::encode(1, &pdu);
        s.write_all(&frame).unwrap();
        s.flush().unwrap();
        let mut resp = vec![0u8; 5];
        s.read_exact(&mut resp).unwrap(); // exception-ответ RTU: unit+func(0x83)+exc+CRC
        // молчание: неизвестный unit 9 (read timeout)
        let pdu = Request::ReadHoldingRegisters { addr: 0, qty: 1 }.encode();
        s.write_all(&rtu::encode(9, &pdu)).unwrap();
        s.flush().unwrap();
        let _ = s.read(&mut [0u8; 4]);

        thread::sleep(Duration::from_millis(80));
        let g = log.lock().unwrap();
        let exc = g.iter().find(|e| e.dir == "TX" && !e.ok && e.unit == Some(1)).expect("exception записан");
        assert_eq!(exc.text, "exc 02", "текст exception: {}", exc.text);
        assert_eq!(exc.func, Some(3));
        let silent = g.iter().find(|e| e.dir == "TX" && e.unit == Some(9)).expect("молчание записано");
        assert!(!silent.ok);
        assert!(silent.text.contains("9"), "текст молчания: {}", silent.text);
        server.stop();
    }

    #[test]
    fn bank_error_simulator_silent_exception_delay() {
        use std::time::Instant;
        let mut bank = crate::SimBank::new();
        for u in 1..=3 {
            bank.add_unit(u, crate::DataSizes::uniform(4));
        }
        assert!(bank.set_behavior(1, 150, false, None), "задержка для unit 1");
        assert!(bank.set_behavior(2, 0, true, None), "unit 2 — молчать");
        assert!(bank.set_behavior(3, 0, false, Some(4)), "принудительный exception для unit 3");
        assert!(!bank.set_behavior(9, 0, true, None), "неизвестного unit настроить нельзя");
        let server = serve_bank(bank, "127.0.0.1:0").expect("bind");
        let pdu = Request::ReadHoldingRegisters { addr: 0, qty: 1 }.encode();

        // unit 1: ответ с задержкой ~150 мс
        let mut s1 = TcpStream::connect(server.addr).expect("connect");
        let _ = s1.set_read_timeout(Some(Duration::from_millis(800)));
        let t0 = Instant::now();
        s1.write_all(&mbap::MbapFrame { transaction: 1, unit: 1, pdu: pdu.clone() }.encode()).unwrap();
        s1.flush().unwrap();
        let mut head = vec![0u8; 6];
        s1.read_exact(&mut head).unwrap();
        let dt = t0.elapsed();
        let total = mbap::frame_len(&head).unwrap();
        let mut rest = vec![0u8; total - 6];
        s1.read_exact(&mut rest).unwrap();
        assert!(dt >= Duration::from_millis(120), "unit 1 должен отвечать с задержкой: {:?}", dt);
        let mut full = head;
        full.extend_from_slice(&rest);
        assert_eq!(mbap::parse(&full).unwrap().unit, 1);

        // unit 3: принудительный exception 04 вместо данных
        s1.write_all(&mbap::MbapFrame { transaction: 2, unit: 3, pdu }.encode()).unwrap();
        s1.flush().unwrap();
        let mut head = vec![0u8; 6];
        s1.read_exact(&mut head).unwrap();
        let total = mbap::frame_len(&head).unwrap();
        let mut rest = vec![0u8; total - 6];
        s1.read_exact(&mut rest).unwrap();
        let mut full = head;
        full.extend_from_slice(&rest);
        assert_eq!(mbap::parse(&full).unwrap().pdu, vec![0x83, 0x04], "exception 04 для unit 3");

        // unit 2 (silent): отдельное соединение — ответа нет
        let mut s2 = TcpStream::connect(server.addr).expect("connect");
        let _ = s2.set_read_timeout(Some(Duration::from_millis(300)));
        let pdu2 = Request::ReadHoldingRegisters { addr: 0, qty: 1 }.encode();
        s2.write_all(&mbap::MbapFrame { transaction: 3, unit: 2, pdu: pdu2 }.encode()).unwrap();
        s2.flush().unwrap();
        let mut buf = [0u8; 16];
        let rr = s2.read(&mut buf);
        let rn = match rr { Ok(n) => n, Err(_) => 0 };
        assert!(rr.is_err(), "unit 2 должен молчать (error simulator): {:?} {:02X?}", rr, &buf[..rn]);
        server.stop();
    }

    #[test]
    fn bank_serves_two_units_independently() {
        let mut bank = crate::SimBank::new();
        bank.add_unit(1, crate::DataSizes::uniform(16));
        bank.add_unit(2, crate::DataSizes::uniform(16));
        bank.get_mut(1).unwrap().holding[0] = 111;
        bank.get_mut(2).unwrap().holding[0] = 222;
        let server = serve_bank(bank, "127.0.0.1:0").expect("bind");
        let mut s = TcpStream::connect(server.addr).expect("connect");
        let _ = s.set_read_timeout(Some(Duration::from_millis(400)));

        let read_unit = |s: &mut TcpStream, unit: u8| -> Option<Vec<u16>> {
            let pdu = Request::ReadHoldingRegisters { addr: 0, qty: 1 }.encode();
            let frame = mbap::MbapFrame { transaction: 1, unit, pdu }.encode();
            s.write_all(&frame).ok()?;
            s.flush().ok()?;
            let mut head = vec![0u8; 6];
            s.read_exact(&mut head).ok()?;
            let total = mbap::frame_len(&head).ok()?;
            let mut rest = vec![0u8; total - 6];
            s.read_exact(&mut rest).ok()?;
            head.extend_from_slice(&rest);
            let f = mbap::parse(&head).ok()?;
            match decode_response(&f.pdu).ok()? {
                Response::Registers(v) => Some(v),
                _ => None,
            }
        };

        assert_eq!(read_unit(&mut s, 1), Some(vec![111]), "unit 1 — свои данные");
        assert_eq!(read_unit(&mut s, 2), Some(vec![222]), "unit 2 — свои данные");
        assert_eq!(read_unit(&mut s, 9), None, "неизвестный unit молчит (таймаут)");

        // адрес вне настроенного диапазона → exception 02
        let pdu = Request::ReadHoldingRegisters { addr: 20, qty: 1 }.encode();
        let frame = mbap::MbapFrame { transaction: 2, unit: 1, pdu }.encode();
        s.write_all(&frame).unwrap();
        s.flush().unwrap();
        let mut head = vec![0u8; 6];
        s.read_exact(&mut head).unwrap();
        let total = mbap::frame_len(&head).unwrap();
        let mut rest = vec![0u8; total - 6];
        s.read_exact(&mut rest).unwrap();
        head.extend_from_slice(&rest);
        let f = mbap::parse(&head).unwrap();
        assert_eq!(f.pdu[0], 0x83, "код функции с флагом ошибки");
        assert_eq!(f.pdu[1], 0x02, "IllegalDataAddress");

        server.stop();
    }

    #[test]
    fn bank_rtu_routes_by_unit() {
        let mut bank = crate::SimBank::new();
        bank.add_unit(3, crate::DataSizes::uniform(8));
        bank.add_unit(4, crate::DataSizes::uniform(8));
        bank.get_mut(3).unwrap().holding[1] = 33;
        bank.get_mut(4).unwrap().holding[1] = 44;
        let server = serve_bank_rtu(bank, "127.0.0.1:0").expect("bind");
        let mut s = TcpStream::connect(server.addr).expect("connect");
        let req = Request::ReadHoldingRegisters { addr: 1, qty: 1 }.encode();
        s.write_all(&rtu::encode(4, &req)).unwrap();
        s.flush().unwrap();
        thread::sleep(Duration::from_millis(120));
        let mut buf = [0u8; 64];
        let n = s.read(&mut buf).unwrap();
        let (unit, pdu) = rtu::parse(&buf[..n]).unwrap();
        assert_eq!(unit, 4, "ответ от запрошенного unit'а");
        assert_eq!(decode_response(&pdu).unwrap(), Response::Registers(vec![44]));
        server.stop();
    }
    #[test]
    fn rtu_roundtrip_and_stop() {
        let server = serve_rtu(Sim::new(1), "127.0.0.1:0").expect("bind");
        let mut s = TcpStream::connect(server.addr).expect("connect");
        let req = Request::WriteSingleRegister {
            addr: 4,
            value: 1234,
        }
        .encode();
        s.write_all(&rtu::encode(1, &req)).unwrap();
        s.flush().unwrap();
        thread::sleep(Duration::from_millis(150));
        assert_eq!(server.clients(), 1);
        assert_eq!(server.sim.lock().unwrap().holding[4], 1234, "write applied");
        server.stop();
        thread::sleep(Duration::from_millis(150));
        assert_eq!(server.clients(), 0);
    }

    #[test]
    fn serial_buf_garbage_then_valid_frame() {
        let mut sim = Sim::new(1);
        let mut buf = vec![0xDE, 0xAD, 0xBE, 0xEF];
        let req = Request::ReadHoldingRegisters { addr: 0, qty: 2 }.encode();
        buf.extend(rtu::encode(1, &req));
        let mut replies = Vec::new();
        process_serial_buf(&mut sim, &mut buf, &mut replies, None, &mut 0u16);
        assert_eq!(replies.len(), 1, "garbage prefix skipped, frame served");
        let expect = mb_proto::pdu::decode_response(&rtu::parse(&replies[0]).unwrap().1).unwrap();
        assert_eq!(expect, Response::Registers(vec![0, 0]));
        assert!(buf.is_empty(), "buffer fully consumed");
    }

    #[test]
    fn serial_buf_bad_crc_dropped_next_frame_served() {
        let mut sim = Sim::new(1);
        let mut frame = rtu::encode(
            1,
            &Request::WriteSingleRegister { addr: 4, value: 77 }.encode(),
        );
        let last = frame.len() - 1;
        frame[last] ^= 0xFF; // corrupt CRC
        let good = rtu::encode(
            1,
            &Request::WriteSingleRegister { addr: 5, value: 88 }.encode(),
        );
        let mut buf = frame;
        buf.extend_from_slice(&good);
        let mut replies = Vec::new();
        process_serial_buf(&mut sim, &mut buf, &mut replies, None, &mut 0u16);
        assert_eq!(replies.len(), 1, "bad-CRC frame dropped, good one served");
        assert_eq!(sim.holding[5], 88, "write after the dropped frame applied");
        assert!(
            !sim.holding.iter().any(|&v| v == 77),
            "corrupted write never applied"
        );
        assert!(buf.is_empty());
    }

    #[test]
    fn serial_buf_incomplete_frame_waits() {
        let mut sim = Sim::new(1);
        let frame = rtu::encode(
            1,
            &Request::ReadHoldingRegisters { addr: 0, qty: 1 }.encode(),
        );
        let (head, _tail) = frame.split_at(frame.len() - 1);
        let mut buf = head.to_vec();
        let mut replies = Vec::new();
        process_serial_buf(&mut sim, &mut buf, &mut replies, None, &mut 0u16);
        assert!(replies.is_empty(), "incomplete frame not served");
        assert_eq!(buf.len(), head.len(), "bytes kept for the next read");
        buf.push(*frame.last().unwrap());
        process_serial_buf(&mut sim, &mut buf, &mut replies, None, &mut 0u16);
        assert_eq!(replies.len(), 1, "frame served once complete");
    }

    #[test]
    fn serial_buf_two_frames_in_one_read() {
        let mut sim = Sim::new(1);
        let a = rtu::encode(
            1,
            &Request::WriteSingleRegister { addr: 0, value: 10 }.encode(),
        );
        let b = rtu::encode(
            1,
            &Request::WriteSingleRegister { addr: 1, value: 20 }.encode(),
        );
        let mut buf = a;
        buf.extend_from_slice(&b);
        let mut replies = Vec::new();
        process_serial_buf(&mut sim, &mut buf, &mut replies, None, &mut 0u16);
        assert_eq!(replies.len(), 2, "both frames served from one read");
        assert_eq!((sim.holding[0], sim.holding[1]), (10, 20));
    }

    #[test]
    fn serial_buf_strips_own_response_echo() {
        // 2-wire RS-485: the slave hears its own reply, then the next request.
        let mut sim = Sim::new(1);
        let req = Request::ReadHoldingRegisters { addr: 0, qty: 1 }.encode();
        let reply = rtu::encode(1, &sim.handle_pdu(&req));
        let next = rtu::encode(
            1,
            &Request::WriteSingleRegister { addr: 2, value: 9 }.encode(),
        );
        let mut buf = reply.clone();
        buf.extend_from_slice(&next);
        strip_own_echo(&mut buf, &reply);
        assert_eq!(buf, next, "echo removed, the following request intact");

        // A request that is NOT the echo must pass untouched.
        let mut buf = next.clone();
        strip_own_echo(&mut buf, &reply);
        assert_eq!(buf, next);
    }

    #[test]
    fn serve_serial_invalid_port_fails_fast() {
        let params = SerialParams {
            port: if cfg!(windows) {
                "\\\\.\\NOSUCHCOMPORT42"
            } else {
                "/dev/mbscada-no-such-port-xyz"
            }
            .into(),
            ..SerialParams::default()
        };
        assert!(
            serve_serial(Sim::new(1), &params).is_err(),
            "missing port must error, not panic"
        );
    }

    #[test]
    fn rtu_frame_len_shapes() {
        // func 3 request: addr, 03, hi, lo, qty-hi, qty-lo, crc-hi, crc-lo
        assert_eq!(rtu_frame_len(&[0x01, 0x03]), Some(8));
        // func 16 needs the byte count first
        assert_eq!(rtu_frame_len(&[0x01, 0x10, 0, 0, 0, 2, 4]), Some(13));
        assert_eq!(rtu_frame_len(&[0x01, 0x10]), Some(7));
        assert_eq!(rtu_frame_len(&[0x01, 0x99]), None);
    }
}

// ---------------------------------------------------------------- монитор обмена (raw log)

/// Одна строка raw-монитора slave-сервера: запрос или ответ кадром.
/// Время — эпоха в мс: UI сам форматирует по своему часовому поясу.
#[derive(Clone, Debug)]
pub struct SimLogEntry {
    pub ts_ms: u64,
    /// "RX" — запрос мастера, "TX" — ответ slave.
    pub dir: &'static str,
    /// Код функции запроса (без 0x80); None — кадр не разобран.
    pub func: Option<u8>,
    /// Slave ID из кадра; None — кадр не разобран.
    pub unit: Option<u8>,
    /// true — нормальный ответ; false — exception/молчание/мусор.
    pub ok: bool,
    pub text: String,
    /// Фактические байты кадра в hex (п. 7: сырой монитор — только байты).
    /// Пусто — системная строка без кадра (молчание, мусор линии).
    pub hex: String,
    /// Монотонный номер записи — инкрементальный сырой монитор (аудит v1.24).
    pub seq: u64,
}

static NEXT_SIM_SEQ: AtomicU64 = AtomicU64::new(1);

/// Байты кадра в hex-строке «11 03 00 02 00 0B 85 C2».
pub fn hex_of(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    let mut s = String::with_capacity(bytes.len() * 3);
    for (i, &b) in bytes.iter().enumerate() {
        if i > 0 {
            s.push(' ');
        }
        s.push(HEX[(b >> 4) as usize] as char);
        s.push(HEX[(b & 0x0F) as usize] as char);
    }
    s
}

/// Кольцевой буфер raw-монитора (общий между сервером и UI-командой).
pub type SimLog = Arc<Mutex<VecDeque<SimLogEntry>>>;

/// Новый пустой буфер монитора (ёмкость 500, старые вытесняются).
pub fn new_sim_log() -> SimLog {
    Arc::new(Mutex::new(VecDeque::new()))
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

/// Дописать строку монитора; буфер не роняет сервер при отравленном мьютексе.
/// `hex` — байты кадра (пусто для системных строк без кадра).
fn log_push(log: &Option<SimLog>, dir: &'static str, func: Option<u8>, unit: Option<u8>, ok: bool, text: String) {
    log_push_hex(log, dir, func, unit, ok, text, "")
}

fn log_push_hex(
    log: &Option<SimLog>,
    dir: &'static str,
    func: Option<u8>,
    unit: Option<u8>,
    ok: bool,
    text: String,
    hex: &str,
) {
    if let Some(l) = log {
        if let Ok(mut g) = l.lock() {
            g.push_front(SimLogEntry {
                ts_ms: now_ms(),
                dir,
                func,
                unit,
                ok,
                text,
                hex: hex.to_string(),
                seq: NEXT_SIM_SEQ.fetch_add(1, Ordering::Relaxed),
            });
            while g.len() > 500 {
                g.pop_back();
            }
        }
    }
}

/// Короткое описание PDU-запроса для монитора: `FC3 addr=0 qty=4`,
/// `FC6 addr=10 val=42`, exception-ответ — `exc 02`.
fn pdu_desc(pdu: &[u8]) -> (Option<u8>, bool, String) {
    if pdu.is_empty() {
        return (None, false, "пустой PDU".into());
    }
    let f = pdu[0];
    if f & 0x80 != 0 {
        let code = pdu.get(1).copied().unwrap_or(0);
        return (Some(f & 0x7F), false, format!("exc {code:02}"));
    }
    let u16_at = |i: usize| -> u16 { (pdu.get(i).copied().unwrap_or(0) as u16) << 8 | pdu.get(i + 1).copied().unwrap_or(0) as u16 };
    let text = match f {
        1..=4 => format!("FC{f} addr={} qty={}", u16_at(1), u16_at(3)),
        5 | 6 => format!("FC{f} addr={} val={}", u16_at(1), u16_at(3)),
        15 | 16 => format!("FC{f} addr={} qty={} n={}", u16_at(1), u16_at(3), u16_at(5)),
        22 => format!("FC{f} addr={} or={} and={}", u16_at(1), u16_at(3), u16_at(5)),
        _ => format!("FC{f}"),
    };
    (Some(f), true, text)
}

// ---------------------------------------------------------------- банк slave-устройств

/// Сервер с несколькими slave-устройствами (`SimBank`): каждый unit отвечает
/// своими данными, неизвестный — молчит. Отдельный тип, чтобы не менять
/// проверенный API одиночного `SimServer`.
pub struct BankServer {
    pub addr: std::net::SocketAddr,
    pub bank: Arc<Mutex<crate::SimBank>>,
    /// Raw-монитор обмена (None — не мониторим).
    pub log: Option<SimLog>,
    stop: Arc<AtomicBool>,
    clients: Arc<AtomicUsize>,
    streams: Arc<Mutex<Vec<TcpStream>>>,
}

impl BankServer {
    pub fn stop(&self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Ok(streams) = self.streams.lock() {
            for s in streams.iter() {
                let _ = s.shutdown(std::net::Shutdown::Both);
            }
        }
    }

    pub fn stopped(&self) -> bool {
        self.stop.load(Ordering::Relaxed)
    }

    pub fn clients(&self) -> usize {
        self.clients.load(Ordering::Relaxed)
    }
}

/// Modbus/TCP (MBAP) сервер с несколькими slave-ID.
pub fn serve_bank(bank: crate::SimBank, addr: &str) -> std::io::Result<BankServer> {
    serve_bank_monitored(bank, addr, None)
}

/// Modbus/TCP сервер с мониторингом обмена (`Some(log)` — писать кадры).
pub fn serve_bank_monitored(
    bank: crate::SimBank,
    addr: &str,
    log: Option<SimLog>,
) -> std::io::Result<BankServer> {
    bank_server(bank, addr, false, log)
}

/// RTU-over-TCP сервер с несколькими slave-ID.
pub fn serve_bank_rtu(bank: crate::SimBank, addr: &str) -> std::io::Result<BankServer> {
    serve_bank_rtu_monitored(bank, addr, None)
}

/// RTU-over-TCP сервер с мониторингом обмена.
pub fn serve_bank_rtu_monitored(
    bank: crate::SimBank,
    addr: &str,
    log: Option<SimLog>,
) -> std::io::Result<BankServer> {
    bank_server(bank, addr, true, log)
}

fn bank_server(
    bank: crate::SimBank,
    addr: &str,
    rtu_mode: bool,
    log: Option<SimLog>,
) -> std::io::Result<BankServer> {
    let listener = TcpListener::bind(addr)?;
    let local = listener.local_addr()?;
    let shared = Arc::new(Mutex::new(bank));
    let stop = Arc::new(AtomicBool::new(false));
    let clients = Arc::new(AtomicUsize::new(0));
    let streams: Arc<Mutex<Vec<TcpStream>>> = Arc::new(Mutex::new(Vec::new()));
    accept_loop_bank(
        listener,
        Arc::clone(&shared),
        rtu_mode,
        Arc::clone(&stop),
        Arc::clone(&clients),
        Arc::clone(&streams),
        log.clone(),
    );
    Ok(BankServer { addr: local, bank: shared, log, stop, clients, streams })
}

fn accept_loop_bank(
    listener: TcpListener,
    bank: Arc<Mutex<crate::SimBank>>,
    rtu_mode: bool,
    stop: Arc<AtomicBool>,
    clients: Arc<AtomicUsize>,
    streams: Arc<Mutex<Vec<TcpStream>>>,
    log: Option<SimLog>,
) {
    thread::spawn(move || {
        let _ = listener.set_nonblocking(true);
        while !stop.load(Ordering::Relaxed) {
            match listener.accept() {
                Ok((s, _)) => {
                    if stop.load(Ordering::Relaxed) {
                        break;
                    }
                    if let Ok(cloned) = s.try_clone() {
                        if let Ok(mut v) = streams.lock() {
                            v.push(cloned);
                        }
                    }
                    let _ = s.set_nonblocking(true);
                    let _ = s.set_nodelay(true);
                    clients.fetch_add(1, Ordering::Relaxed);
                    let guard = ClientGuard(Arc::clone(&clients));
                    let stop2 = Arc::clone(&stop);
                    let bank2 = Arc::clone(&bank);
                    let log2 = log.clone();
                    thread::spawn(move || {
                        let _guard = guard;
                        let _ = serve_conn_bank(s, bank2, rtu_mode, stop2, log2);
                    });
                }
                Err(ref e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                    thread::sleep(Duration::from_millis(50));
                }
                Err(_) => break,
            }
        }
    });
}

fn serve_conn_bank(
    mut stream: TcpStream,
    bank: Arc<Mutex<crate::SimBank>>,
    rtu_mode: bool,
    stop: Arc<AtomicBool>,
    log: Option<SimLog>,
) -> std::io::Result<()> {
    // Блокирующий сокет + короткий read-timeout (аудит v1.24: было
    // nonblocking + sleep(20ms) — до 20 мс лишних на каждый запрос).
    let _ = stream.set_nonblocking(false);
    let _ = stream.set_read_timeout(Some(Duration::from_millis(100)));
    let _ = stream.set_nodelay(true);
    let mut buf: Vec<u8> = Vec::new();
    let mut tmp = [0u8; 2048];
    loop {
        if stop.load(Ordering::Relaxed) {
            return Ok(());
        }
        match stream.read(&mut tmp) {
            Ok(0) => return Ok(()),
            Ok(n) => buf.extend_from_slice(&tmp[..n]),
            Err(ref e)
                if e.kind() == std::io::ErrorKind::WouldBlock
                    || e.kind() == std::io::ErrorKind::TimedOut =>
            {
                continue; // таймаут — только проверить stop
            }
            Err(_) => return Ok(()),
        }
        loop {
            let need = if rtu_mode { rtu_frame_len(&buf) } else { mbap_frame_len(&buf) };
            let need = match need {
                Some(n) => n,
                None => return Ok(()),
            };
            if buf.len() < need {
                break;
            }
            let frame: Vec<u8> = buf.drain(..need).collect();
            // RX: что спросил мастер (даже если ответа не будет — молчание
            // неизвестному unit'у тоже видно в мониторе).
            let rx = match rtu_mode {
                true => rtu::parse(&frame).ok(),
                false => mbap::parse(&frame).ok().map(|m| (m.unit, m.pdu)),
            };
            let (unit, pdu) = match rx {
                Some((u, p)) => (Some(u), Some(p)),
                None => (None, None),
            };
            if let (Some(u), Some(p)) = (unit, pdu.as_deref()) {
                let (func, _ok, text) = pdu_desc(p);
                log_push_hex(&log, "RX", func, Some(u), true, text, &hex_of(&frame));
            } else {
                // Битый/широковещательный кадр: байты видны в мониторе (п. 7).
                log_push_hex(&log, "RX", None, None, false, "неразборный кадр".into(), &hex_of(&frame));
            }
            let (out, delay_ms, known) = {
                let mut g = match bank.lock() {
                    Ok(g) => g,
                    Err(_) => return Ok(()),
                };
                let d = unit.map(|u| g.delay_of(u)).unwrap_or(0);
                let k = unit.map(|u| g.get(u).is_some()).unwrap_or(false);
                (handle_bank_frame(&mut g, &frame, rtu_mode), d, k)
            };
            if delay_ms > 0 {
                // Error simulator: «ответ через N мс» (отзыв v1.13).
                thread::sleep(Duration::from_millis(delay_ms as u64));
            }
            if let Some(out) = out {
                // TX: ответ (exception → ok=false, текст "exc NN").
                let txp = match rtu_mode {
                    true => rtu::parse(&out).ok().map(|(_, p)| p),
                    false => mbap::parse(&out).ok().map(|m| m.pdu),
                };
                match txp {
                    Some(p) => {
                        let (func, ok, text) = pdu_desc(&p);
                        log_push_hex(&log, "TX", func, unit, ok, text, &hex_of(&out));
                    }
                    None => log_push_hex(&log, "TX", None, unit, false, "ответ не разобран".into(), &hex_of(&out)),
                }
                if stream.write_all(&out).is_err() {
                    return Ok(());
                }
                let _ = stream.flush();
            } else if let Some(u) = unit {
                // Молчание: неизвестный unit — норма шины; настроенный silent —
                // error simulator. В мониторе различимо (отзыв v1.13).
                let why = if known { "молчит (error simulator)" } else { "молчит (нет в банке)" };
                log_push(&log, "TX", None, Some(u), false, format!("unit {u} {why}"));
            }
        }
        if buf.len() > 65536 {
            return Ok(());
        }
    }
}

fn handle_bank_frame(bank: &mut crate::SimBank, frame: &[u8], rtu_mode: bool) -> Option<Vec<u8>> {
    if rtu_mode {
        let (unit, pdu) = rtu::parse(frame).ok()?;
        bank.handle_pdu(unit, &pdu).map(|r| rtu::encode(unit, &r))
    } else {
        let parsed = mbap::parse(frame).ok()?;
        let unit = parsed.unit;
        let pdu = bank.handle_pdu(unit, &parsed.pdu)?;
        Some(
            mbap::MbapFrame {
                transaction: parsed.transaction,
                unit,
                pdu,
            }
            .encode(),
        )
    }
}
