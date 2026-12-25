//! Turns shared text into a YouTube video id. Nothing else from the phone ever reaches Kodi.
use url::Url;

/// The first YouTube video link in `text`, as its 11-character id.
pub fn resolve(text: &str) -> Option<String> {
    text.split_whitespace().find_map(|word| {
        // Share sheets wrap links in words and punctuation.
        let link = &word[word.find("http")?..];
        let link = link.trim_end_matches(|c: char| !c.is_ascii_alphanumeric() && !"-_/".contains(c));
        video_id(&Url::parse(link).ok()?)
    })
}

fn video_id(url: &Url) -> Option<String> {
    if !matches!(url.scheme(), "http" | "https") {
        return None;
    }
    let mut path = url.path_segments()?;
    let first = path.next()?;
    let id = match url.host_str()? {
        "youtu.be" => first.to_string(),
        "youtube.com" | "www.youtube.com" | "m.youtube.com" | "music.youtube.com" => match first {
            "watch" => url.query_pairs().find(|(k, _)| k == "v")?.1.into_owned(),
            "shorts" | "live" | "embed" => path.next()?.to_string(),
            _ => return None,
        },
        _ => return None,
    };
    let valid = id.len() == 11 && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_');
    valid.then_some(id)
}

#[cfg(test)]
mod tests {
    use super::resolve;

    #[test]
    fn share_texts() {
        let id = Some("dQw4w9WgXcQ");
        for (text, want) in [
            ("https://youtu.be/dQw4w9WgXcQ?si=abc123", id),
            ("https://www.youtube.com/watch?v=dQw4w9WgXcQ&t=42s", id),
            ("https://m.youtube.com/watch?list=PL123&v=dQw4w9WgXcQ", id),
            ("https://music.youtube.com/watch?v=dQw4w9WgXcQ", id),
            ("https://youtube.com/shorts/dQw4w9WgXcQ?feature=share", id),
            ("https://www.youtube.com/live/dQw4w9WgXcQ", id),
            ("Watch this: https://youtu.be/dQw4w9WgXcQ.", id),
            ("(https://youtu.be/dQw4w9WgXcQ)", id),
            ("see https://example.com then https://youtu.be/dQw4w9WgXcQ", id),
            ("https://youtube.com.evil.example/watch?v=dQw4w9WgXcQ", None),
            ("https://youtu.be/short", None),
            ("https://www.youtube.com/watch?v=dQw4w9WgXcQ%26x%3D1", None),
            ("https://www.youtube.com/playlist?list=PL123", None),
            ("plugin://plugin.video.youtube/play/?video_id=dQw4w9WgXcQ", None),
            ("file:///etc/passwd", None),
            ("", None),
        ] {
            assert_eq!(resolve(text).as_deref(), want, "{text:?}");
        }
    }
}
