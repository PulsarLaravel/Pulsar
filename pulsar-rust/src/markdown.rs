use spatie_markdown::MarkdownRenderer;

pub fn render(source: &str) -> laravel::Result<String> {
    MarkdownRenderer::new()
        .to_html(source)
        .map_err(|error| laravel::Error::msg(error.to_string()))
}

#[cfg(test)]
mod tests {
    use super::render;

    #[test]
    fn renders_markdown() {
        let html = render("## Service\n\nOil **changed**.").expect("renders");

        assert!(html.contains(r#"<h2 id="service">Service</h2>"#), "{html}");
        assert!(html.contains("<strong>changed</strong>"), "{html}");
    }

    #[test]
    fn scripts_and_javascript_links_never_render() {
        let html = render(
            "<script>alert(1)</script>\n\n[x](javascript:alert(1)) <img src=x onerror=alert(1)>",
        )
        .expect("renders");

        for unsafe_part in ["<script", "javascript:", "<img"] {
            assert!(!html.contains(unsafe_part), "{html} contains {unsafe_part}");
        }
    }
}
