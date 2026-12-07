pub(crate) fn safe_url(url: &str, schemes: &[&str], relative: bool) -> bool {
    if url.is_empty()
        || url.starts_with("//")
        || url.contains('\\')
        || url.chars().any(|c| c.is_control() || c.is_whitespace())
    {
        return false;
    }
    if let Some((scheme, authority)) = url.split_once("://")
        && schemes.contains(&scheme)
    {
        return !authority.starts_with(['/', '?', '#'])
            && url::Url::parse(url).is_ok_and(|parsed| {
                parsed.host().is_some()
                    && parsed.username().is_empty()
                    && parsed.password().is_none()
            });
    }
    if url.starts_with('/') {
        let path = url.split(['?', '#']).next().unwrap_or("");
        return percent_encoding::percent_decode_str(path)
            .decode_utf8()
            .is_ok_and(|path| !path.contains('\\') && !path.split('/').any(|part| part == ".."));
    }
    relative
        && !url
            .split(['/', '?', '#'])
            .next()
            .unwrap_or("")
            .contains(':')
}

#[cfg(feature = "brick-widget")]
pub(super) fn safe_poster(url: &str) -> bool {
    let path = url.split(['?', '#']).next().unwrap_or("");
    !path.is_empty()
        && !url.contains(',')
        && percent_encoding::percent_decode_str(path)
            .decode_utf8()
            .is_ok_and(|decoded| {
                !decoded.contains('\\') && !decoded.split('/').any(|part| part == "..")
            })
        && safe_url(url, &["http", "https"], true)
}
