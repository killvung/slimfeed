use axum::response::Html;

pub(super) fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

pub(super) fn page(title: &str, body: String) -> Html<String> {
    let title = esc(title);
    Html(format!("<!doctype html><html><head><title>{title}</title><meta charset=utf-8>
<style>body{{font-family:system-ui;max-width:900px;margin:2rem auto;padding:0 1rem}} .card{{border:1px solid #ccc;border-radius:8px;padding:1rem;margin:.5rem 0}} input{{max-width:420px;width:90%}} .meta{{color:#666;font-size:.85em}}</style></head><body>{body}</body></html>"))
}
