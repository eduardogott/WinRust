//! Sizes and dates of files, read from the disk when a search asks for them. The index holds names only: with sizes and dates
//! it would be 18 MB bigger for 1.5 million files at all times, a start would have to read the whole MFT, and every write on
//! the disk would wake the service. Instead, what a broad search has read is kept for two minutes after the last one, and the
//! journal says which of it has changed since.
use crate::*;
use record::{Record, Size};
use std::sync::{MutexGuard, atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicUsize, Ordering::{Acquire, Relaxed, Release}}};
use winrust_common::search::filter::Meta;

const KEEP: Duration = Duration::from_secs(120);
/// So few files are read again in a moment: Windows keeps their records in its own cache. No table is made for them.
const FEW: usize = 20_000;

/// 12 bytes per record number.
struct Table {
    size: Vec<AtomicU64>, // 0: not read, GONE, 1: a folder, else the size + 2
    time: Vec<AtomicU32>,
    jid: u64,
    usn: i64, // nothing in it is older than this place in the journal
    used: Instant,
}

const GONE: u64 = u64::MAX;

impl Table {
    fn new(len: usize, jid: u64, usn: i64) -> Table {
        Table { size: (0..len).map(|_| AtomicU64::new(0)).collect(), time: (0..len).map(|_| AtomicU32::new(0)).collect(), jid, usn, used: Instant::now() }
    }

    /// None: not read yet. Some(None): the file was gone, or did not say.
    fn get(&self, rec: u32) -> Option<Option<Meta>> {
        let size = self.size.get(rec as usize)?.load(Acquire);
        let meta = || Meta { dir: size == 1, size: size.saturating_sub(2), time: self.time[rec as usize].load(Relaxed) as u64 };
        (size > 0).then(|| (size != GONE).then(meta))
    }

    fn put(&self, rec: u32, m: Option<&Meta>) {
        if let Some(size) = self.size.get(rec as usize) {
            self.time[rec as usize].store(m.map_or(0, |m| u32::try_from(m.time).unwrap_or(u32::MAX)), Relaxed);
            size.store(m.map_or(GONE, |m| if m.dir { 1 } else { m.size.saturating_add(2).min(GONE - 1) }), Release);
        }
    }

    fn forget(&self, frn: u64) {
        if let Some(size) = self.size.get((frn & REC_MASK) as usize) {
            size.store(0, Relaxed);
        }
    }
}

/// A handle to the volume of one thread: calls on a shared one would wait for each other.
struct Volume(HANDLE, Vec<u8>);

impl Drop for Volume {
    fn drop(&mut self) {
        unsafe { CloseHandle(self.0) };
    }
}

impl Volume {
    fn open(drive: char) -> Option<Volume> {
        Some(Volume(open_volume(drive).ok()?, vec![0u8; 12 + 4096]))
    }

    fn record(&mut self, rec: u32) -> Option<Record> {
        let ask = NTFS_FILE_RECORD_INPUT_BUFFER { FileReferenceNumber: rec as i64 };
        let (out, mut n) = (&mut self.1, 0u32);
        let ok = unsafe {
            DeviceIoControl(self.0, FSCTL_GET_NTFS_FILE_RECORD, &ask as *const _ as _, size_of::<NTFS_FILE_RECORD_INPUT_BUFFER>() as u32, out.as_mut_ptr() as _, out.len() as u32, &mut n, ptr::null_mut())
        };
        let b = &out[..(n as usize).min(out.len())];
        // NTFS answers for the nearest record in use below the one asked for
        if ok == 0 || b.len() < 12 || u64::from_le_bytes(b[..8].try_into().ok()?) & REC_MASK != rec as u64 {
            return None;
        }
        record::parse(&b[12..])
    }

    /// None: the file is gone.
    fn meta(&mut self, rec: u32) -> Option<Meta> {
        let r = self.record(rec)?;
        let size = match r.size {
            Size::Known(n) => n,
            Size::In(other) => match self.record(other)?.size { Size::Known(n) => n, _ => self.ask_size(rec, r.sequence)? },
            Size::Ask => self.ask_size(rec, r.sequence)?,
        };
        Some(Meta { dir: r.dir, size, time: r.time })
    }

    /// Opens the file for its attributes only: nothing is read, and a file in the cloud stays there.
    fn ask_size(&self, rec: u32, sequence: u64) -> Option<u64> {
        let id = FILE_ID_DESCRIPTOR { dwSize: size_of::<FILE_ID_DESCRIPTOR>() as u32, Type: FileIdType, Anonymous: FILE_ID_DESCRIPTOR_0 { FileId: (sequence << 48 | rec as u64) as i64 } };
        unsafe {
            let h = OpenFileById(self.0, &id, FILE_READ_ATTRIBUTES, FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE, ptr::null(), FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT);
            if h == INVALID_HANDLE_VALUE {
                return None;
            }
            let mut n = 0i64;
            let ok = GetFileSizeEx(h, &mut n) != 0;
            CloseHandle(h);
            ok.then_some(n as u64)
        }
    }

    /// Forgets what changed since the table was last used. False: the journal no longer tells.
    fn catch_up(&self, t: &mut Table) -> bool {
        let mut buf = vec![0u8; 1 << 16];
        loop {
            let rd = READ_USN_JOURNAL_DATA_V0 { StartUsn: t.usn, ReasonMask: u32::MAX, ReturnOnlyOnClose: 0, Timeout: 0, BytesToWaitFor: 0, UsnJournalID: t.jid };
            let mut n = 0u32;
            let ok = unsafe {
                DeviceIoControl(self.0, FSCTL_READ_USN_JOURNAL, &rd as *const _ as _, size_of::<READ_USN_JOURNAL_DATA_V0>() as u32, buf.as_mut_ptr() as _, buf.len() as u32, &mut n, ptr::null_mut())
            };
            if ok == 0 || n < 8 {
                return false;
            }
            t.usn = i64::from_le_bytes(buf[..8].try_into().unwrap());
            if n == 8 {
                return true;
            }
            records(&buf[..n as usize], |frn, _, _, _| t.forget(frn));
        }
    }
}

/// A place in the journal the names are consistent with, and how many record numbers the index has.
#[derive(Clone, Copy)]
pub(crate) struct At {
    pub(crate) jid: u64,
    pub(crate) usn: i64,
    pub(crate) len: usize,
}

pub(crate) struct Metas {
    table: Mutex<Option<Table>>,
    turn: AtomicU64,
    sweeping: AtomicBool,
}

pub(crate) static METAS: Metas = Metas { table: Mutex::new(None), turn: AtomicU64::new(0), sweeping: AtomicBool::new(false) };

impl Metas {
    /// `f(hit, what the disk says)` for the files of `hits` (in the order of their records: neighbours share a read), as many
    /// as fit in `budget`; and how many were looked at. A newer search ends this one: whoever types on waits for the last text
    /// only, and what was read is there for it.
    pub(crate) fn look<T: Send>(&'static self, drive: char, at: At, hits: &[u64], budget: Duration, f: impl Fn(u64, &Meta) -> Option<T> + Sync) -> (Vec<T>, usize) {
        let turn = self.turn.fetch_add(1, Relaxed) + 1;
        let mut table = self.lock();
        let end = Instant::now() + budget;
        if let Some(t) = table.as_mut() {
            t.used = Instant::now();
            if t.jid != at.jid || !Volume::open(drive).is_some_and(|v| v.catch_up(t)) {
                *table = None;
            }
        }
        if table.is_none() && hits.len() > FEW {
            *table = Some(Table::new(at.len, at.jid, at.usn));
            self.sweep();
        }
        let known = table.as_ref();
        let out = look_with(hits, |rec| known.and_then(|t| t.get(rec)), || Volume::open(drive), |v, rec| {
            let m = v.meta(rec);
            if let Some(t) = known {
                t.put(rec, m.as_ref());
            }
            m
        }, || Instant::now() >= end || self.turn.load(Relaxed) != turn, f);
        if let Some(t) = table.as_mut() {
            t.used = Instant::now();
        }
        out
    }

    fn lock(&self) -> MutexGuard<'_, Option<Table>> {
        self.table.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Frees the table two minutes after its last use.
    fn sweep(&'static self) {
        if self.sweeping.swap(true, Relaxed) {
            return;
        }
        thread::spawn(move || loop {
            thread::sleep(KEEP / 4);
            let mut t = self.lock();
            if t.as_ref().is_none_or(|t| t.used.elapsed() >= KEEP) {
                *t = None;
                self.sweeping.store(false, Relaxed); // under the lock: a new table starts a new sweep
                return;
            }
        });
    }
}

/// The threads of `look`. Each opens its own `volume` at the first record that is not `known`; `stop` is asked every few reads.
fn look_with<V, T: Send>(hits: &[u64], known: impl Fn(u32) -> Option<Option<Meta>> + Sync, volume: impl Fn() -> Option<V> + Sync, read: impl Fn(&mut V, u32) -> Option<Meta> + Sync,
    stop: impl Fn() -> bool + Sync, f: impl Fn(u64, &Meta) -> Option<T> + Sync) -> (Vec<T>, usize) {
    const BLOCK: usize = 1024;
    let (next, done) = (AtomicUsize::new(0), AtomicUsize::new(0));
    let work = || {
        let (mut out, mut v, mut seen, mut reads) = (Vec::new(), None, 0, 0u32);
        'all: while let Some(block) = hits.get(next.fetch_add(1, Relaxed) * BLOCK..).filter(|b| !b.is_empty()) {
            for &h in &block[..block.len().min(BLOCK)] {
                let rec = hit_rec(h);
                let m = match known(rec) {
                    Some(m) => m,
                    None => {
                        if reads % 32 == 0 && stop() {
                            break 'all;
                        }
                        reads += 1;
                        if v.is_none() {
                            v = volume();
                        }
                        let Some(v) = v.as_mut() else { break 'all };
                        read(v, rec)
                    }
                };
                seen += 1; // also a file that is gone by now
                out.extend(m.and_then(|m| f(h, &m)));
            }
        }
        done.fetch_add(seen, Relaxed);
        out
    };
    let threads = thread::available_parallelism().map_or(1, |n| n.get()).min(8).min(hits.len().div_ceil(BLOCK)).max(1);
    let out = thread::scope(|s| {
        let jobs: Vec<_> = (0..threads).map(|_| s.spawn(work)).collect();
        jobs.into_iter().flat_map(|j| j.join().unwrap_or_default()).collect()
    });
    (out, done.into_inner())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(size: u64) -> Meta {
        Meta { dir: false, size, time: 5 }
    }

    #[test]
    fn a_table_remembers_until_the_journal_names_the_file() {
        let t = Table::new(10, 1, 0);
        assert_eq!(t.get(3), None);
        t.put(3, Some(&file(0)));
        t.put(4, Some(&Meta { dir: true, size: 0, time: u64::MAX }));
        t.put(5, None);
        t.put(99, Some(&file(1))); // a file made since
        assert_eq!((t.get(3), t.get(5), t.get(99)), (Some(Some(file(0))), Some(None), None));
        assert_eq!(t.get(4), Some(Some(Meta { dir: true, size: 0, time: u32::MAX as u64 })));
        t.forget(7 << 48 | 3);
        t.forget(1 << 47);
        assert_eq!(t.get(3), None);
    }

    #[test]
    fn looks_at_every_file_once_and_goes_on_where_it_was_stopped() {
        let hits: Vec<u64> = (0..50_000).collect();
        let t = Table::new(50_000, 1, 0);
        let reads = AtomicUsize::new(0);
        let run = |limit: usize| look_with(&hits, |r| t.get(r), || Some(()), |_, r| {
            reads.fetch_add(1, Relaxed);
            let m = (r != 7).then_some(file(r as u64)); // number 7 is gone
            t.put(r, m.as_ref());
            m
        }, || reads.load(Relaxed) >= limit, |h, m| (m.size % 1000 == 0).then_some(h));
        let (_, done) = run(20_000);
        assert!((20_000..30_000).contains(&done), "{done}");
        assert_eq!(run(0).1, done, "all of it known");
        let (mut out, done) = run(usize::MAX);
        out.sort_unstable();
        assert_eq!((done, out), (50_000, (0..50).map(|i| i * 1000).collect::<Vec<u64>>()));
        assert!(reads.load(Relaxed) <= 50_000, "read once");
        assert_eq!(look_with(&hits, |_| None, || None::<()>, |_, _| None, || false, |h, _| Some(h)), (vec![], 0), "no volume, nothing looked at");
        assert_eq!(look_with(&[], |_| None, || Some(()), |_, _| None, || false, |h, _| Some(h)), (vec![], 0));
    }

    // cargo test --release bench_filters -- --ignored --nocapture
    #[test]
    #[ignore]
    fn bench_filters_over_1_5m_names() {
        let mut idx = Index::new();
        for (i, n) in ["Users", "Alice", "src", "app", "node_modules", "pkg"].iter().enumerate() {
            idx.insert(10 + i as u64, if i == 0 { 0 } else { 9 + i as u64 }, n);
        }
        for i in 100..1_500_000u64 {
            idx.insert(i, 15, &format!("Some_File_Name_{i}.dat"));
        }
        let t = Instant::now();
        let hits = idx.par_filter_map(|rec, n| Some(hit(rec, n, "")));
        eprintln!("every name a hit: {:?}", t.elapsed());
        let t = Instant::now();
        let table = Table::new(1_500_000, 1, 0);
        eprintln!("table of {} MB: {:?}", (1_500_000 * 12) >> 20, t.elapsed());
        for round in ["first", "again"] {
            let t = Instant::now();
            let (out, done) = look_with(&hits, |r| table.get(r), || Some(()), |_, r| {
                let m = file(r as u64);
                table.put(r, Some(&m));
                Some(m)
            }, || false, |h, m| (m.size > 1_499_000).then_some(h));
            eprintln!("{round}, without the disk: {done} files, {} fit, {:?}", out.len(), t.elapsed());
        }
        let sh = Mutex::new(Shared { idx, jid: 1, usn: 0, saved: None });
        for q in ["folder:src ext:dat", "folder:nowhere", "name_77 -ext:tmp"] {
            let t = Instant::now();
            let out = filtered::answer(&sh, 'C', q, &[], filtered::BUDGET);
            eprintln!("{q}: {} rows, {:?}", out.lines().count(), t.elapsed());
        }
    }
}
