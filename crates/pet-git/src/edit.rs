//! 수정 범위: 파일 안에서 수정 대상 텍스트의 줄 범위.

/// `needle`이 `content`에서 처음 나오는 곳의 줄 범위(1부터, 양끝 포함). 없거나 빈 needle이면 None.
pub fn locate_lines(content: &str, needle: &str) -> Option<(u32, u32)> {
    if needle.is_empty() {
        return None;
    }
    let at = content.find(needle)?;
    let start = content[..at].matches('\n').count() + 1;
    // 끝의 줄바꿈은 다음 줄을 범위에 넣지 않는다
    let body = needle.strip_suffix('\n').unwrap_or(needle);
    let end = start + body.matches('\n').count();
    Some((start as u32, end as u32))
}
