//! Fetches files whose size and SHA-256 are known beforehand. Anything else is thrown away unread.

use std::fs::{self, File};
use std::io::{Read, Seek, Write};
use std::path::Path;
use std::sync::mpsc::{RecvTimeoutError, sync_channel};
use std::thread;
use std::time::{Duration, Instant};

use sha2::{Digest, Sha256};
use ureq::Agent;

use crate::game::Download;
use crate::record::{hash, hex, write};
use crate::{At, Result, Trouble};

const PIECE: usize = 128 << 10;
/// How long a server may stay silent in the middle of a file.
const PATIENCE: Duration = Duration::from_secs(45);

/// The content of a file, from `folder` if it is there already. `tell` hears how many bytes have come and stops the
/// download by answering false.
pub fn fetch(file: &Download, folder: &Path, tell: &mut dyn FnMut(u64) -> bool) -> Result<Vec<u8>> {
    let kept = folder.join(&file.sha256);
    if let Ok(bytes) = fs::read(&kept)
        && is_expected(file, &bytes)
    {
        return Ok(bytes);
    }
    let bytes = download(file, tell)?;
    if !is_expected(file, &bytes) {
        return Err(Trouble::Changed { name: file.file_name() });
    }
    fs::create_dir_all(folder).at(folder)?;
    write(&kept, &bytes)?;
    Ok(bytes)
}

fn is_expected(file: &Download, bytes: &[u8]) -> bool {
    bytes.len() as u64 == file.size && hash(bytes) == file.sha256
}

/// Asks a server for a short answer, such as the number of the newest version.
pub fn ask(url: &str) -> Option<Vec<u8>> {
    agent().get(url).header("User-Agent", "onesona").call().ok()?.into_body().with_config().limit(1 << 20).read_to_vec().ok()
}

/// Addresses of releases lead to other servers. All of them have to use HTTPS.
fn agent() -> Agent {
    let settings = Agent::config_builder().https_only(true).timeout_connect(Some(Duration::from_secs(20)));
    settings.timeout_recv_response(Some(Duration::from_secs(30))).build().into()
}

fn download(file: &Download, tell: &mut dyn FnMut(u64) -> bool) -> Result<Vec<u8>> {
    let offline = |reason: &dyn ToString| Trouble::Offline { name: file.file_name(), reason: reason.to_string() };
    let mut body = agent().get(&file.url).call().map_err(|error| offline(&error))?.into_body();
    let mut source = body.as_reader().take(file.size + 1);
    let mut bytes = Vec::with_capacity(file.size as usize);
    loop {
        let before = bytes.len();
        source.by_ref().take(PIECE as u64).read_to_end(&mut bytes).map_err(|error| offline(&error))?;
        if bytes.len() == before {
            return Ok(bytes);
        }
        if !tell(bytes.len() as u64) {
            return Err(Trouble::Cancelled);
        }
    }
}

/// Fetches a file that is too large for memory. When the connection breaks or the player stops, what has come stays in
/// `place`, and the next call goes on from there.
pub fn save(file: &Download, place: &Path, tell: &mut dyn FnMut(u64) -> bool) -> Result<()> {
    save_with(&agent(), file, place, tell)
}

fn save_with(agent: &Agent, file: &Download, place: &Path, tell: &mut dyn FnMut(u64) -> bool) -> Result<()> {
    let mut part = Part::open(place, tell)?;
    while part.size < file.size {
        let before = part.size;
        match pour(agent, file, &mut part, tell) {
            // A large file outlives many connections. As long as some of it comes, go on.
            Err(Trouble::Offline { .. }) if part.size > before => thread::sleep(Duration::from_secs(1)),
            result => result?,
        }
    }
    if part.size != file.size || hex(&part.hash.finalize()) != file.sha256 {
        drop(part.file);
        fs::remove_file(place).at(place)?;
        return Err(Trouble::Changed { name: file.file_name() });
    }
    Ok(())
}

/// The beginning of a file that is on its way.
struct Part<'a> {
    place: &'a Path,
    file: File,
    size: u64,
    hash: Sha256,
}

impl<'a> Part<'a> {
    fn open(place: &'a Path, tell: &mut dyn FnMut(u64) -> bool) -> Result<Self> {
        let mut file = File::options().read(true).write(true).create(true).truncate(false).open(place).at(place)?;
        let (mut size, mut hash, mut piece) = (0, Sha256::new(), vec![0; PIECE]);
        loop {
            let count = file.read(&mut piece).at(place)?;
            if count == 0 {
                return Ok(Self { place, file, size, hash });
            }
            hash.update(&piece[..count]);
            size += count as u64;
            if !tell(size) {
                return Err(Trouble::Cancelled);
            }
        }
    }

    fn add(&mut self, bytes: &[u8]) -> Result<()> {
        self.file.write_all(bytes).at(self.place)?;
        self.hash.update(bytes);
        self.size += bytes.len() as u64;
        Ok(())
    }

    fn restart(&mut self) -> Result<()> {
        (self.size, self.hash) = (0, Sha256::new());
        self.file.set_len(0).and_then(|()| self.file.rewind()).at(self.place)
    }
}

/// Asks a server for the rest of a file and adds what comes.
fn pour(agent: &Agent, file: &Download, part: &mut Part, tell: &mut dyn FnMut(u64) -> bool) -> Result<()> {
    let offline = |reason: &dyn ToString| Trouble::Offline { name: file.file_name(), reason: reason.to_string() };
    let refused = || Trouble::Refused { name: file.file_name() };
    let answer = agent.get(&file.url).header("Range", format!("bytes={}-", part.size)).call().map_err(|error| match error {
        ureq::Error::StatusCode(_) => refused(),
        error => offline(&error),
    })?;
    let header = |name| answer.headers().get(name).and_then(|value| value.to_str().ok()).unwrap_or_default();
    // Google answers with a page when too many people have wanted a file on one day.
    if header("content-type").starts_with("text/html") {
        return Err(refused());
    }
    if answer.status() != 206 {
        part.restart()?;
    }
    let rest = file.size - part.size;
    if header("content-length").parse().is_ok_and(|length: u64| length != rest) {
        return Err(Trouble::Changed { name: file.file_name() });
    }

    // Reading waits for as long as the server is silent. In a thread of its own, it does not keep the player from stopping.
    let (sender, pieces) = sync_channel(4);
    let mut source = answer.into_body().into_reader().take(rest);
    thread::spawn(move || {
        loop {
            let mut piece = Vec::with_capacity(PIECE);
            let end = source.by_ref().take(PIECE as u64).read_to_end(&mut piece);
            let is_last = piece.len() < PIECE;
            if sender.send((piece, end.err())).is_err() || is_last {
                break;
            }
        }
    });
    let (before, mut heard) = (part.size, Instant::now());
    loop {
        match pieces.recv_timeout(Duration::from_millis(500)) {
            Ok((piece, error)) => {
                part.add(&piece)?;
                heard = Instant::now();
                if let Some(error) = error {
                    return Err(offline(&error));
                }
            }
            Err(RecvTimeoutError::Disconnected) if part.size == before => return Err(offline(&"the server sent nothing")),
            Err(RecvTimeoutError::Disconnected) => return Ok(()),
            Err(RecvTimeoutError::Timeout) if heard.elapsed() > PATIENCE => {
                return Err(offline(&"the server stopped in the middle"));
            }
            Err(RecvTimeoutError::Timeout) => {}
        }
        if !tell(part.size) {
            return Err(Trouble::Cancelled);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::io::{BufRead, BufReader};
    use std::net::TcpListener;

    use super::*;

    /// Answers one request after another: how many bytes of the file to send at most, or a whole answer of its own.
    enum Answer {
        Rest(usize),
        Whole,
        Page,
    }

    /// A server that keeps `content`, and its file with the size and hash of `expected`.
    fn serve(content: Vec<u8>, expected: &[u8], answers: Vec<Answer>) -> Download {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/file.7z", listener.local_addr().unwrap());
        thread::spawn(move || {
            for answer in answers {
                let (mut stream, _) = listener.accept().unwrap();
                let lines = BufReader::new(stream.try_clone().unwrap()).lines().map(Result::unwrap);
                let head: Vec<String> = lines.take_while(|line| !line.is_empty()).map(|line| line.to_lowercase()).collect();
                let range = head.iter().find_map(|line| line.strip_prefix("range: bytes=")?.strip_suffix('-')).unwrap();
                let rest = &content[range.parse::<usize>().unwrap()..];
                let (status, kind, body, sent) = match answer {
                    Answer::Rest(sent) => ("206 Partial Content", "application/octet-stream", rest, sent.min(rest.len())),
                    Answer::Whole => ("200 OK", "application/octet-stream", &content[..], content.len()),
                    Answer::Page => ("200 OK", "text/html; charset=utf-8", &b"Too many people"[..], 15),
                };
                let length = body.len();
                let head =
                    format!("HTTP/1.1 {status}\r\nContent-Type: {kind}\r\nContent-Length: {length}\r\nConnection: close\r\n\r\n");
                stream.write_all(&[head.as_bytes(), &body[..sent]].concat()).unwrap();
            }
        });
        Download { name: None, url, size: expected.len() as u64, sha256: hash(expected), to: String::new(), unpack: None }
    }

    fn content() -> Vec<u8> {
        (0..700_000_u32).map(|i| (i.wrapping_mul(i) >> 7) as u8).collect()
    }

    fn try_save(file: &Download, place: &Path) -> Result<()> {
        save_with(&Agent::new_with_defaults(), file, place, &mut |_| true)
    }

    #[test]
    fn goes_on_after_the_connection_breaks() {
        let folder = tempfile::tempdir().unwrap();
        let place = folder.path().join("part");
        fs::write(&place, &content()[..1000]).unwrap();
        let file = serve(content(), &content(), vec![Answer::Rest(300_000), Answer::Rest(usize::MAX)]);
        let mut heard = Vec::new();
        save_with(&Agent::new_with_defaults(), &file, &place, &mut |done| {
            heard.push(done);
            true
        })
        .unwrap();
        assert!(fs::read(&place).unwrap() == content());
        assert!(heard[0] == 1000 && heard.is_sorted() && heard.last() == Some(&700_000));
        // Nobody answers any more, and nobody has to.
        try_save(&file, &place).unwrap();
    }

    #[test]
    fn starts_again_when_the_server_does() {
        let folder = tempfile::tempdir().unwrap();
        let place = folder.path().join("part");
        fs::write(&place, b"something else").unwrap();
        try_save(&serve(content(), &content(), vec![Answer::Whole]), &place).unwrap();
        assert!(fs::read(&place).unwrap() == content());
    }

    #[test]
    fn keeps_what_came_when_refused_or_stopped() {
        let folder = tempfile::tempdir().unwrap();
        let place = folder.path().join("part");
        fs::write(&place, &content()[..1000]).unwrap();
        let page = serve(content(), &content(), vec![Answer::Page]);
        assert!(matches!(try_save(&page, &place), Err(Trouble::Refused { .. })));
        assert_eq!(fs::metadata(&place).unwrap().len(), 1000);

        let file = serve(content(), &content(), vec![Answer::Rest(usize::MAX)]);
        let stopped = save_with(&Agent::new_with_defaults(), &file, &place, &mut |done| done < 200_000);
        assert!(matches!(stopped, Err(Trouble::Cancelled)));
        let part = fs::read(&place).unwrap();
        assert!(part.len() >= 200_000 && content().starts_with(&part));
    }

    #[test]
    fn throws_away_another_file() {
        let folder = tempfile::tempdir().unwrap();
        let place = folder.path().join("part");
        let mut other = content();
        other[650_000] ^= 1;
        let file = serve(other, &content(), vec![Answer::Rest(usize::MAX)]);
        assert!(matches!(try_save(&file, &place), Err(Trouble::Changed { .. })));
        assert!(!place.exists());

        // Another length is noticed before anything is downloaded.
        let file = serve(content()[..5000].to_vec(), &content(), vec![Answer::Rest(usize::MAX)]);
        assert!(matches!(try_save(&file, &place), Err(Trouble::Changed { .. })));
    }
}
