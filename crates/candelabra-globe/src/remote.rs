//! Pictures an SVG names by address: the OpenStreetMap tiles of the
//! Outdoor designer's site map, which its plan picture (an SVG made by the
//! app core) draws under the area. A browser fetches them itself; the
//! native renderers draw SVG with resvg, which fetches nothing, so they ask
//! here. Only the tile servers of the app's map styles are fetched, two at
//! a time, with the app's name; what came is kept for the session.

use std::collections::{HashMap, VecDeque};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, OnceLock};

/// How many fetches run at once (the tile servers ask for few).
const WORKERS: usize = 2;
/// What is kept (tiles of ~20 kB).
const KEEP: usize = 600;

enum Entry {
    Queued,
    Ready(Arc<Vec<u8>>),
    Failed,
}

#[derive(Default)]
struct Shared {
    entries: HashMap<String, Entry>,
    order: VecDeque<String>,
    queue: VecDeque<String>,
    workers: usize,
}

fn shared() -> &'static (Mutex<Shared>, Condvar) {
    static SHARED: OnceLock<(Mutex<Shared>, Condvar)> = OnceLock::new();
    SHARED.get_or_init(|| (Mutex::new(Shared::default()), Condvar::new()))
}

static GENERATION: AtomicU64 = AtomicU64::new(0);

/// The addresses that may be fetched: the map styles' tile servers.
fn allowed(url: &str) -> bool {
    eulumdat::area::sitemap::STYLES.iter().any(|style| {
        let head = style.url.split("{z}").next().unwrap_or_default();
        if head.contains("{s}") {
            ["a", "b", "c"]
                .iter()
                .any(|s| url.starts_with(&head.replace("{s}", s)))
        } else {
            url.starts_with(head)
        }
    })
}

/// The picture at `url` when it came; else it is asked for (once) and
/// `None` is the answer for now. [`generation`] counts what came.
pub fn get(url: &str) -> Option<Arc<Vec<u8>>> {
    if !allowed(url) {
        return None;
    }
    let (lock, wake) = shared();
    let mut s = lock.lock().unwrap();
    match s.entries.get(url) {
        Some(Entry::Ready(bytes)) => return Some(bytes.clone()),
        Some(_) => return None,
        None => {}
    }
    s.entries.insert(url.to_string(), Entry::Queued);
    s.queue.push_back(url.to_string());
    if s.workers < WORKERS {
        s.workers += 1;
        std::thread::spawn(work);
    }
    wake.notify_one();
    None
}

/// Changes whenever a picture came (pictures drawn with [`get`] are drawn
/// again then).
pub fn generation() -> u64 {
    GENERATION.load(Ordering::Relaxed)
}

/// Pictures asked for that have not come yet.
pub fn pending() -> usize {
    let (lock, _) = shared();
    let s = lock.lock().unwrap();
    s.entries
        .values()
        .filter(|e| matches!(e, Entry::Queued))
        .count()
}

/// An SVG names a picture by an address [`get`] may fetch.
pub fn names_remote(svg: &str) -> bool {
    svg.contains("href=\"https://")
}

fn work() {
    let (lock, wake) = shared();
    loop {
        let url = {
            let mut s = lock.lock().unwrap();
            loop {
                if let Some(url) = s.queue.pop_front() {
                    break url;
                }
                let (next, timeout) = wake
                    .wait_timeout(s, std::time::Duration::from_secs(30))
                    .unwrap();
                s = next;
                if timeout.timed_out() && s.queue.is_empty() {
                    s.workers -= 1;
                    return;
                }
            }
        };
        let got = crate::tiles::bytes(&url);
        let mut s = lock.lock().unwrap();
        s.entries.insert(
            url.clone(),
            match got {
                Ok(bytes) => Entry::Ready(Arc::new(bytes)),
                Err(_) => Entry::Failed,
            },
        );
        s.order.push_back(url);
        while s.order.len() > KEEP {
            if let Some(old) = s.order.pop_front() {
                s.entries.remove(&old);
            }
        }
        drop(s);
        GENERATION.fetch_add(1, Ordering::Relaxed);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_map_styles_tile_servers() {
        assert!(allowed("https://tile.openstreetmap.org/19/1/2.png"));
        assert!(allowed("https://b.tile.openstreetmap.fr/hot/17/1/2.png"));
        assert!(!allowed("https://example.com/tile.png"));
        assert!(!allowed("http://tile.openstreetmap.org/1/1/1.png"));
        assert!(get("https://example.com/x.png").is_none());
        assert_eq!(pending(), 0, "nothing asked for");
        assert!(names_remote(
            r#"<image href="https://tile.openstreetmap.org/1/1/1.png"/>"#
        ));
    }
}
