//! What the elevated step is asked to do, and a saved state, as bytes. Everything read back is bounded and checked. Pure.
use super::vars::{self, Change, Var};

const MAGIC: &[u8] = b"WRENV1\n";
pub const MOST_BYTES: usize = 48 << 20;
const MOST_VARS: usize = 4000;
const MOST_DATA: usize = vars::VALUE_MOST * 2 + 2;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Job {
    /// For the system's variables.
    pub changes: Vec<Change>,
    /// (SHA-256 of the file as it was loaded, its new bytes)
    pub hosts: Option<([u8; 32], Vec<u8>)>,
}

fn put(out: &mut Vec<u8>, b: &[u8]) {
    out.extend((b.len() as u32).to_le_bytes());
    out.extend(b);
}

fn put_value(out: &mut Vec<u8>, v: &Option<(u32, Vec<u8>)>) {
    match v {
        Some((ty, data)) => {
            out.push(1);
            out.extend(ty.to_le_bytes());
            put(out, data);
        }
        None => out.push(0),
    }
}

struct Reader<'a>(&'a [u8]);

impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        let (head, rest) = self.0.split_at_checked(n)?;
        self.0 = rest;
        Some(head)
    }

    fn byte(&mut self) -> Option<u8> {
        self.take(1).map(|b| b[0])
    }

    fn number(&mut self) -> Option<u32> {
        self.take(4).and_then(|b| b.try_into().ok()).map(u32::from_le_bytes)
    }

    fn block(&mut self, most: usize) -> Option<&'a [u8]> {
        let n = self.number()? as usize;
        (n <= most).then(|| self.take(n)).flatten()
    }

    fn name(&mut self) -> Option<String> {
        String::from_utf8(self.block(vars::NAME_MOST * 4)?.to_vec()).ok().filter(|n| vars::name_ok(n))
    }

    fn value(&mut self) -> Option<Option<(u32, Vec<u8>)>> {
        match self.byte()? {
            0 => Some(None),
            1 => Some(Some((self.number()?, self.block(MOST_DATA)?.to_vec()))),
            _ => None,
        }
    }
}

impl Job {
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut out = MAGIC.to_vec();
        out.extend((self.changes.len() as u32).to_le_bytes());
        for c in &self.changes {
            put(&mut out, c.name.as_bytes());
            put_value(&mut out, &c.old);
            put_value(&mut out, &c.new);
        }
        match &self.hosts {
            Some((hash, bytes)) => {
                out.push(1);
                out.extend(hash);
                put(&mut out, bytes);
            }
            None => out.push(0),
        }
        out
    }

    /// None for anything that is not exactly such a job: a value that would be written must be a plain string.
    pub fn from_bytes(bytes: &[u8]) -> Option<Job> {
        let mut r = Reader(bytes.strip_prefix(MAGIC).filter(|_| bytes.len() <= MOST_BYTES)?);
        let n = r.number()? as usize;
        if n > MOST_VARS {
            return None;
        }
        let mut job = Job::default();
        for _ in 0..n {
            let c = Change { name: r.name()?, old: r.value()?, new: r.value()? };
            if let Some((ty, data)) = &c.new {
                Var { name: c.name.clone(), ty: *ty, data: data.clone() }.text().filter(|t| t.encode_utf16().count() < vars::VALUE_MOST)?;
            }
            job.changes.push(c);
        }
        match r.byte()? {
            0 => {}
            1 => {
                let hash = r.take(32)?.try_into().ok()?;
                job.hosts = Some((hash, r.block(super::hosts::MOST_BYTES)?.to_vec()));
            }
            _ => return None,
        }
        r.0.is_empty().then_some(job)
    }
}

/// A saved state: the user's variables, the system's.
pub fn state_bytes(user: &[Var], system: &[Var]) -> Vec<u8> {
    let mut out = MAGIC.to_vec();
    for set in [user, system] {
        out.extend((set.len() as u32).to_le_bytes());
        for v in set {
            put(&mut out, v.name.as_bytes());
            put_value(&mut out, &Some((v.ty, v.data.clone())));
        }
    }
    out
}

pub fn state_from(bytes: &[u8]) -> Option<[Vec<Var>; 2]> {
    let mut r = Reader(bytes.strip_prefix(MAGIC).filter(|_| bytes.len() <= MOST_BYTES)?);
    let mut sets = [vec![], vec![]];
    for set in &mut sets {
        let n = r.number()? as usize;
        if n > MOST_VARS {
            return None;
        }
        for _ in 0..n {
            // names Windows accepted once are taken back as they were
            let name = String::from_utf8(r.block(4096)?.to_vec()).ok()?;
            let (ty, data) = r.value()??;
            set.push(Var { name, ty, data });
        }
    }
    r.0.is_empty().then_some(sets)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_job_comes_back_and_nothing_else_passes() {
        let v = Var::new("A", "1", false);
        let job = Job { changes: vars::diff(&[], std::slice::from_ref(&v)), hosts: Some(([7; 32], b"1.1.1.1 a".to_vec())) };
        let bytes = job.to_bytes();
        assert_eq!(Job::from_bytes(&bytes), Some(job));
        for cut in 0..bytes.len() {
            assert_eq!(Job::from_bytes(&bytes[..cut]), None, "{cut}");
        }
        assert_eq!(Job::from_bytes(&[bytes.clone(), vec![0]].concat()), None);
        for (name, ty, data) in [("a=b", 1, vec![]), ("ok", 4, vec![0; 4]), ("ok", 1, vec![b'a', 0, 0, 0, b'b', 0])] {
            let bad = Job { changes: vec![Change { name: name.into(), old: None, new: Some((ty, data)) }], hosts: None };
            assert_eq!(Job::from_bytes(&bad.to_bytes()), None, "{name} {ty}");
        }
        let mut huge = MAGIC.to_vec();
        huge.extend(u32::MAX.to_le_bytes());
        assert_eq!(Job::from_bytes(&huge), None);
    }

    #[test]
    fn a_saved_state_comes_back() {
        let u = vec![Var::new("u", "1", true)];
        let s = vec![Var { name: "d".into(), ty: 4, data: vec![1, 0, 0, 0] }];
        assert_eq!(state_from(&state_bytes(&u, &s)), Some([u, s]));
        assert_eq!(state_from(b"junk"), None);
    }
}
