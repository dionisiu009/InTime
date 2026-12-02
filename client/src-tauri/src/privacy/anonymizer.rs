use regex::Regex;

/// Селективне маскування персональних даних перед передаванням до зовнішнього LLM-шлюзу.
pub fn mask_sensitive_tokens(input: &str) -> String {
    let email_re = Regex::new(r"[A-Za-z0-9._%+-]+@[A-Za-z0-9.-]+\.[A-Za-z]{2,}").unwrap();
    let phone_re = Regex::new(r"\+?\d[\d\s()-]{7,}\d").unwrap();

    let step1 = email_re.replace_all(input, "<EMAIL>");
    phone_re.replace_all(&step1, "<PHONE>").into_owned()
}
