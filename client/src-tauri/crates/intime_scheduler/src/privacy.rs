use regex::Regex;

/// Селективне маскування персональних ідентифікаторів перед зверненням до зовнішнього LLM.
pub fn mask_sensitive_tokens(input: &str) -> String {
    let email_re = Regex::new(r"[A-Za-z0-9._%+-]+@[A-Za-z0-9.-]+\.[A-Za-z]{2,}").unwrap();
    let card_re = Regex::new(r"\b(?:\d[ -]*?){13,16}\b").unwrap();
    let phone_re = Regex::new(r"\+?\d[\d\s()-]{8,}\d").unwrap();
    let amount_re = Regex::new(r"\b\d+(?:[.,]\d{1,2})?\s?(?:UAH|USD|EUR|грн|\$|€)").unwrap();

    let s1 = email_re.replace_all(input, "<EMAIL>");
    let s2 = card_re.replace_all(&s1, "<ACCOUNT>");
    let s3 = amount_re.replace_all(&s2, "<AMOUNT>");
    phone_re.replace_all(&s3, "<PHONE>").into_owned()
}
