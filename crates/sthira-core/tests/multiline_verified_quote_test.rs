use sha2::Digest;
use sthira_core::{epistemic::VerifiedQuote, vault};

#[test]
fn an_exact_contiguous_wrapped_quote_preserves_conditions_and_offsets() {
    let quote =
        "If seedlings are newly planted,\nextra watering applies only during the first dry week.";
    let source =
        format!("# Watering guide\n\n{quote}\n\nOther recorded practices remain unchanged.");
    let verified =
        VerifiedQuote::verify(&source, &vault::compute_content_hash(&source), quote).unwrap();
    assert_eq!(verified.text, quote);
    assert_eq!(&source[verified.start..verified.end], quote);
}
#[test]
fn wrapped_quotes_do_not_bypass_code_or_blockquote_exclusions() {
    for source in ["```text\nIf seedlings are newly planted,\nextra watering applies only during the first dry week.\n```", "> If seedlings are newly planted,\n> extra watering applies only during the first dry week."] {
        assert!(VerifiedQuote::verify(source, &vault::compute_content_hash(source), source).is_err());
    }
}
#[test]
fn edited_words_in_a_wrapped_quote_are_not_verified() {
    let source =
        "If seedlings are newly planted,\nextra watering applies only during the first dry week.";
    let changed = source.replace("only", "always");
    assert!(VerifiedQuote::verify(source, &vault::compute_content_hash(source), &changed).is_err());
}

#[test]
fn exact_crlf_wrapped_prose_keeps_original_bytes_and_offsets() {
    let quote = "Required sample\r\nremains sealed.";
    let source = format!(
        "{}# Recorded practice\r\n\r\n{quote}\r\n",
        "\r\n".repeat(64)
    );
    let verified =
        VerifiedQuote::verify(&source, &vault::compute_content_hash(&source), quote).unwrap();
    assert_eq!(verified.text, quote);
    assert_eq!(&source[verified.start..verified.end], quote);
    assert_eq!(
        verified.quote_hash,
        format!("{:x}", sha2::Sha256::digest(quote.as_bytes()))
    );
}

#[test]
fn crlf_prefixes_cannot_shift_code_or_blockquote_exclusion_offsets() {
    let code_quote = "Required sample\r\nremains sealed.";
    let quote = "Required sample\r\n> remains sealed.";
    for (source, claimed) in [
        (
            format!("{}```text\r\n{code_quote}\r\n```", "\r\n".repeat(64)),
            code_quote,
        ),
        (format!("{}> {quote}", "\r\n".repeat(64)), quote),
    ] {
        assert!(
            VerifiedQuote::verify(&source, &vault::compute_content_hash(&source), claimed).is_err(),
            "Quoted code or blockquote was accepted: {source:?}"
        );
    }
}

#[test]
fn shorter_or_different_fences_do_not_end_a_wrapped_code_exclusion() {
    let quote = "The sample remains sealed,\nand opens after recorded review.";
    for source in [
        format!("````markdown\n```text\n{quote}\n```\n````"),
        format!("```markdown\n~~~text\n{quote}\n~~~\n```"),
        format!("~~~markdown\n```text\n{quote}\n```\n~~~"),
    ] {
        assert!(
            VerifiedQuote::verify(&source, &vault::compute_content_hash(&source), quote).is_err(),
            "Quoted code was accepted: {source:?}"
        );
    }
}

#[test]
fn normalized_crlf_claims_cannot_bypass_code_or_blockquote_exclusions() {
    let quote = "Required  sample remains sealed.";
    let claimed = "Required sample remains sealed.";
    for source in [
        format!("{}```text\r\n{quote}\r\n```", "\r\n".repeat(64)),
        format!("{}> {quote}", "\r\n".repeat(64)),
    ] {
        assert!(
            VerifiedQuote::verify(&source, &vault::compute_content_hash(&source), claimed).is_err(),
            "Normalized excluded quote was accepted: {source:?}"
        );
    }
}

#[test]
fn crlf_utf8_prose_keeps_exact_normalized_claim_and_sentence_snap_offsets() {
    let quote = "The sample remains sealed until the recorded review finishes.";
    let source = format!("{}{quote}\r\n", "界\r\n".repeat(4));
    for claimed in [
        quote.replace("sample remains", "sample  remains"),
        quote.replace("sealed until", "sealed before"),
    ] {
        let verified =
            VerifiedQuote::verify(&source, &vault::compute_content_hash(&source), &claimed)
                .unwrap();
        assert_eq!(verified.text, quote);
        assert_eq!(verified.start, source.find(quote).unwrap());
        assert_eq!(&source[verified.start..verified.end], quote);
        assert_eq!(
            verified.quote_hash,
            format!("{:x}", sha2::Sha256::digest(quote.as_bytes()))
        );
    }
}

#[test]
fn crlf_utf8_sentence_snap_keeps_the_code_exclusion() {
    let quote = "The sample remains sealed until the recorded review finishes.";
    let source = format!("{}```text\r\n{quote}\r\n```", "界\r\n".repeat(4));
    let claimed = quote.replace("sealed until", "sealed before");
    assert!(
        VerifiedQuote::verify(&source, &vault::compute_content_hash(&source), &claimed).is_err()
    );
}
