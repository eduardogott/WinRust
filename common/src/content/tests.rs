use super::*;
use std::fs;

fn grep(query: &str, paths: &[&str], cache: &Mutex<Cache>, alive: bool) -> Vec<Hit> {
    let query = parse(query).unwrap().unwrap();
    let paths: Vec<String> = paths.iter().map(|p| p.to_string()).collect();
    let files = stat(&paths, &query, &|| true);
    let mut run = Run::new(&query, cache);
    run.grep(&files, &|| alive, &|_| ());
    run.into_hits()
}

fn names(hits: &[Hit]) -> Vec<&str> {
    hits.iter().map(|h| h.path.rsplit('\\').next().unwrap_or("")).collect()
}

#[test]
fn newest_first_and_the_cache_skips_the_rest() {
    let dir = std::env::temp_dir().join(format!("winrust-grep-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let (a, b, c, s) = (dir.join("a.txt"), dir.join("b.txt"), dir.join("c.txt"), dir.join("s.txt"));
    fs::write(&a, "one\nThe NEEDLE").unwrap();
    fs::write(&b, "haystack").unwrap();
    fs::write(&c, "needle, newer").unwrap();
    fs::write(&s, "ab").unwrap();
    let day = |d: u64| std::time::UNIX_EPOCH + Duration::from_secs(d * 86400);
    for (f, d) in [(&a, 100), (&c, 200)] {
        fs::File::options().write(true).open(f).unwrap().set_modified(day(d)).unwrap();
    }
    let (a, b, c, s) = (a.to_str().unwrap(), b.to_str().unwrap(), c.to_str().unwrap(), s.to_str().unwrap());
    let all = [b, a, c, "C:\\no such file"];
    let cache = Mutex::new(Cache::default());
    for _ in 0..2 {
        let hits = grep("text:needle", &all, &cache, true);
        assert_eq!(names(&hits), ["c.txt", "a.txt"]);
        assert_eq!((hits[1].snippet.line, hits[1].snippet.text.as_str(), hits[1].plain), (2, "The NEEDLE", true));
    }
    assert!(grep("text:needle", &all, &cache, false).is_empty());
    assert_eq!(names(&grep("text:needle -newer", &all, &cache, true)), ["a.txt"]);
    assert_eq!(names(&grep(r"text:/need\w+,/", &all, &cache, true)), ["c.txt"]);
    assert_eq!(names(&grep("text:needle modified:1970-07", &all, &cache, true)), ["c.txt"], "filters go by the file");
    let needle = ["needle".to_string()];
    let stamp = |p: &str| stat(&[p.to_string()], &parse("text:x").unwrap().unwrap(), &|| true)[0].stamp;
    assert_eq!(lock(&cache).may_hold(b, stamp(b), &needle), Some(false));
    assert_eq!(lock(&cache).may_hold(a, stamp(a), &needle), Some(true));
    // a short file with a short word: still read the second time
    let cache = Mutex::new(Cache::default());
    for _ in 0..2 {
        assert_eq!(grep("text:ab", &[s], &cache, true).len(), 1);
    }
    assert!(grep("text:abc", &[s], &cache, true).is_empty());
    fs::remove_dir_all(dir).unwrap();
}
