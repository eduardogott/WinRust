//! Scanners in the network, and what their pages need. The language is eSCL, which nearly every scanner of the last ten years
//! speaks (AirScan, Mopria): no driver is needed. How the bytes travel is not known here: see `Net`.
//!
//! What devices really do, against what the standard says, was learned with the author's own ScanFlow.
mod discover;
mod escl;
mod page;
mod xml;

pub use discover::{Found, look, sweep};
pub use escl::{Able, Client, Colour, Feed, Paper, Trouble, Wanted};
pub use page::{Pose, Scanned, compact};

use std::time::Duration;

pub struct Request<'a> {
    pub method: &'a str,
    pub url: &'a str,
    /// Another name for the header `Host`.
    pub host: Option<&'a str>,
    /// XML, when it is not empty.
    pub body: &'a str,
    /// How long to wait for a connection and for the answer.
    pub connect: Duration,
    pub answer: Duration,
    /// Bytes of the answer at most.
    pub most: usize,
}

#[derive(Default, Debug)]
pub struct Answer { pub code: u16, pub location: Option<String>, pub server: Option<String>, pub body: Vec<u8> }

/// A connection to a device in the local network: no proxy, no redirects, and its certificate, which it made itself, is not checked.
pub trait Net: Sync {
    fn send(&self, r: &Request) -> Result<Answer, String>;
}

#[cfg(test)]
mod tests;
