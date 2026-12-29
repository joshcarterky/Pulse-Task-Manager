//! Session, local ETW byte counts. Never save the events or examine endpoint fields.
use super::*;
use std::sync::{Arc, Mutex};
use windows_sys::{Win32::System::Diagnostics::Etw::*, core::GUID};
const PROVIDER: GUID = GUID::from_u128(0x7dd42a49_5329_4832_8dfd_43d979153a88);
pub type Bytes = HashMap<u32, (u64, u64)>;
type Sink = Mutex<Bytes>;
pub(super) fn record(id: u16, head: [u8; 8], counts: &mut Bytes) {
    let sent = match id {
        10 | 26 | 42 | 58 => true,
        11 | 27 | 43 | 59 => false,
        _ => return,
    };
    let pid = u32::from_le_bytes(head[..4].try_into().unwrap());
    let size = u32::from_le_bytes(head[4..].try_into().unwrap()) as u64;
    if pid == 0 {
        return;
    }
    let item = counts.entry(pid).or_default();
    if sent { item.1 += size } else { item.0 += size }
}
unsafe extern "system" fn consume(event: *mut EVENT_RECORD) {
    unsafe {
        let e = &*event;
        let g = e.EventHeader.ProviderId;
        if g.data1 != PROVIDER.data1
            || g.data2 != PROVIDER.data2
            || g.data3 != PROVIDER.data3
            || g.data4 != PROVIDER.data4
            || e.UserData.is_null()
            || e.UserDataLength < 8
            || e.UserContext.is_null()
        {
            return;
        }
        // The installed kernel network manifest starts these TCP/UDP events with PID and size.
        let head = std::ptr::read_unaligned(e.UserData.cast::<[u8; 8]>());
        if let Ok(mut table) = (&*e.UserContext.cast::<Sink>()).lock() {
            record(e.EventHeader.EventDescriptor.Id, head, &mut table)
        }
    }
}
pub struct Trace {
    session: CONTROLTRACE_HANDLE,
    consumer: Option<PROCESSTRACE_HANDLE>,
    props: Box<[u64; 256]>,
    bytes: Arc<Sink>,
    worker: Option<std::thread::JoinHandle<()>>,
}
impl Trace {
    pub fn start() -> Result<Self, u32> {
        unsafe {
            let mut name = wide(&format!("PulseNative-usage-{}", std::process::id()));
            let mut props = Box::new([0u64; 256]);
            let p = &mut *props.as_mut_ptr().cast::<EVENT_TRACE_PROPERTIES>();
            p.Wnode.BufferSize = 2048;
            p.Wnode.Flags = WNODE_FLAG_TRACED_GUID;
            p.Wnode.ClientContext = 1;
            p.LogFileMode = EVENT_TRACE_REAL_TIME_MODE | EVENT_TRACE_NO_PER_PROCESSOR_BUFFERING;
            p.BufferSize = 64;
            p.MinimumBuffers = 4;
            p.MaximumBuffers = 16;
            p.FlushTimer = 1;
            p.LoggerNameOffset = size_of::<EVENT_TRACE_PROPERTIES>() as u32;
            let mut session = zeroed();
            let err = StartTraceW(&mut session, name.as_ptr(), p);
            if err != 0 {
                #[cfg(test)]
                eprintln!("StartTraceW failed {err}");
                return Err(err);
            }
            let mut trace = Trace {
                session,
                props,
                consumer: None,
                worker: None,
                bytes: Arc::default(),
            };
            let err = EnableTraceEx2(session, &PROVIDER, 1, 4, 0, 0, 2000, null());
            if err != 0 {
                #[cfg(test)]
                eprintln!("EnableTraceEx2 failed {err}");
                return Err(err);
            }
            let sink = trace.bytes.clone();
            let mut log: EVENT_TRACE_LOGFILEW = zeroed();
            log.LoggerName = name.as_mut_ptr();
            log.Anonymous1.ProcessTraceMode =
                PROCESS_TRACE_MODE_REAL_TIME | PROCESS_TRACE_MODE_EVENT_RECORD;
            log.Anonymous2.EventRecordCallback = Some(consume);
            log.Context = Arc::as_ptr(&sink).cast_mut().cast();
            let consumer = OpenTraceW(&mut log);
            if consumer.Value == u64::MAX {
                let code = GetLastError();
                #[cfg(test)]
                eprintln!("OpenTraceW failed {code}");
                return Err(code);
            }
            trace.consumer = Some(consumer);
            trace.worker = Some(
                std::thread::Builder::new()
                    .name("Pulse usage".into())
                    .spawn(move || {
                        ProcessTrace(&consumer, 1, null(), null());
                        drop(sink);
                    })
                    .map_err(|_| 8u32)?,
            );
            Ok(trace)
        }
    }
    pub fn drain(&self) -> Bytes {
        self.bytes
            .lock()
            .map(|mut m| std::mem::take(&mut *m))
            .unwrap_or_default()
    }
}
impl Drop for Trace {
    fn drop(&mut self) {
        unsafe {
            ControlTraceW(
                self.session,
                null(),
                self.props.as_mut_ptr().cast(),
                EVENT_TRACE_CONTROL_STOP,
            );
            if let Some(h) = self.consumer.take() {
                CloseTrace(h);
            }
            if let Some(w) = self.worker.take() {
                let _ = w.join();
            }
        }
    }
}

pub const CHANNEL: &str = r"\\.\pipe\PulseNetwork-v1";
pub fn packet(rows: Bytes, buf: &mut Vec<u8>) {
    buf.clear();
    for (pid, (rx, tx)) in rows {
        buf.extend(pid.to_le_bytes());
        buf.extend(rx.to_le_bytes());
        buf.extend(tx.to_le_bytes());
    }
    if buf.is_empty() {
        buf.resize(20, 0)
    }
}
