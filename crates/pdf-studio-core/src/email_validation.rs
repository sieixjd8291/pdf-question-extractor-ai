use regex::Regex;
use serde::{Deserialize, Serialize};
use std::sync::OnceLock;

const ALLOWED_PROVIDER_DOMAINS: &[&str] = &[
    "gmail.com",
    "googlemail.com",
    "outlook.com",
    "hotmail.com",
    "live.com",
    "msn.com",
    "proton.me",
    "protonmail.com",
    "pm.me",
    "protonmail.ch",
    "icloud.com",
    "me.com",
    "mac.com",
    "yahoo.com",
    "ymail.com",
    "github.com",
    "users.noreply.github.com",
];

const DISPOSABLE_DOMAINS: &[&str] = &[
    "mailinator.com",
    "10minutemail.com",
    "tempmail.com",
    "guerrillamail.com",
    "sharklasers.com",
    "trashmail.com",
    "yopmail.com",
    "throwawaymail.com",
    "fakeinbox.com",
];

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EmailValidationResult {
    pub valid: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub domain: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub is_academic: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub provider_name: Option<String>,
}

fn email_regex() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r"^[a-zA-Z0-9._%+-]+@([a-zA-Z0-9.-]+\.[a-zA-Z]{2,})$").expect("valid email regex")
    })
}

pub fn validate_official_email(email: &str) -> EmailValidationResult {
    let trimmed = email.trim().to_lowercase();
    if trimmed.is_empty() {
        return EmailValidationResult {
            valid: false,
            reason: Some("Email address is required.".to_string()),
            domain: None,
            is_academic: None,
            provider_name: None,
        };
    }

    let Some(caps) = email_regex().captures(&trimmed) else {
        return EmailValidationResult {
            valid: false,
            reason: Some("Please enter a valid email format (e.g. name@gmail.com).".to_string()),
            domain: None,
            is_academic: None,
            provider_name: None,
        };
    };

    let domain = caps[1].to_string();

    if DISPOSABLE_DOMAINS.contains(&domain.as_str()) {
        return EmailValidationResult {
            valid: false,
            reason: Some("Temporary or disposable email addresses are not permitted.".to_string()),
            domain: Some(domain),
            is_academic: None,
            provider_name: None,
        };
    }

    if ALLOWED_PROVIDER_DOMAINS.contains(&domain.as_str()) {
        let provider_name = if domain.contains("gmail") || domain.contains("google") {
            "Gmail"
        } else if domain.contains("outlook")
            || domain.contains("hotmail")
            || domain.contains("live")
            || domain.contains("msn")
        {
            "Outlook"
        } else if domain.contains("proton") || domain.contains("pm.me") {
            "Proton Mail"
        } else if domain.contains("icloud") || domain.contains("me.com") {
            "iCloud"
        } else if domain.contains("yahoo") {
            "Yahoo"
        } else if domain.contains("github") {
            "GitHub"
        } else {
            "Official Provider"
        };

        return EmailValidationResult {
            valid: true,
            reason: None,
            domain: Some(domain),
            is_academic: None,
            provider_name: Some(provider_name.to_string()),
        };
    }

    let is_academic = domain.ends_with(".edu")
        || domain.contains(".edu.")
        || domain.ends_with(".ac.uk")
        || domain.contains(".ac.")
        || domain.ends_with(".ac");

    if is_academic {
        return EmailValidationResult {
            valid: true,
            reason: None,
            domain: Some(domain),
            is_academic: Some(true),
            provider_name: Some("Academic / Institutional".to_string()),
        };
    }

    let is_gov_or_org =
        domain.ends_with(".gov") || domain.contains(".gov.") || domain.ends_with(".org");
    if is_gov_or_org {
        return EmailValidationResult {
            valid: true,
            reason: None,
            domain: Some(domain),
            is_academic: None,
            provider_name: Some("Official Organization".to_string()),
        };
    }

    EmailValidationResult {
        valid: false,
        reason: Some(
            "Only official email providers (Gmail, Outlook, Proton, iCloud) or academic (.edu, .ac) and institutional domains are allowed.".to_string(),
        ),
        domain: Some(domain),
        is_academic: None,
        provider_name: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_trusted_and_academic_domains() {
        let gmail = validate_official_email("  Student@Gmail.com ");
        assert!(gmail.valid);
        assert_eq!(gmail.provider_name.as_deref(), Some("Gmail"));

        let edu = validate_official_email("prof@mit.edu");
        assert!(edu.valid);
        assert_eq!(edu.is_academic, Some(true));

        let ac_in = validate_official_email("scholar@iitb.ac.in");
        assert!(ac_in.valid);
        assert_eq!(ac_in.is_academic, Some(true));

        let disposable = validate_official_email("user@mailinator.com");
        assert!(!disposable.valid);

        let random = validate_official_email("user@randomxyz.xyz");
        assert!(!random.valid);
    }
}
