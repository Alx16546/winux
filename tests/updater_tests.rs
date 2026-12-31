use serde_json::json;
use winux::core::updater::{
    build_startup_command, build_windows_update_script, evaluate_release, format_display_version,
    is_newer_version, is_trusted_github_url, parse_release_json, parse_semver_tuple,
    UpdateStatus,
};

#[test]
fn semver_parsing_comparison_and_display_formatting() {
    assert_eq!(parse_semver_tuple("1.3.6"), Some((1, 3, 6)));
    assert_eq!(parse_semver_tuple("v1.3.6"), Some((1, 3, 6)));
    assert_eq!(parse_semver_tuple("alpha 1.3.7"), Some((1, 3, 7)));
    assert_eq!(parse_semver_tuple("Winux alpha 1.4.0"), Some((1, 4, 0)));
    assert_eq!(parse_semver_tuple("v1.3.7-beta.1"), Some((1, 3, 7)));
    assert_eq!(parse_semver_tuple("1.4"), Some((1, 4, 0)));
    assert_eq!(parse_semver_tuple("sin-version"), None);

    assert!(is_newer_version("1.3.5", "v1.3.6"));
    assert!(is_newer_version("1.3.6", "alpha 1.4.0"));
    assert!(is_newer_version("1.3.6", "v2.0.0"));
    assert!(!is_newer_version("1.3.6", "v1.3.6"));
    assert!(!is_newer_version("1.3.6", "v1.3.5"));
    assert!(!is_newer_version("1.3.6", "draft"));

    assert_eq!(format_display_version("v1.3.7"), "alpha 1.3.7");
    assert_eq!(format_display_version("1.4"), "alpha 1.4.0");
    assert_eq!(format_display_version("Winux alpha 2.0.1"), "alpha 2.0.1");
}

#[test]
fn trusted_github_urls_and_release_json_parsing() {
    assert!(is_trusted_github_url(
        "https://github.com/Alx16546/winux/releases/tag/v1.3.7"
    ));
    assert!(is_trusted_github_url(
        "https://github.com/Alx16546/winux/releases/download/v1.3.7/Winux-v1.3.7-Windows-x64.zip"
    ));
    assert!(is_trusted_github_url(
        "https://objects.githubusercontent.com/github-production-release-asset/foo?sig=1&exp=2"
    ));
    assert!(is_trusted_github_url(
        "https://release-assets.githubusercontent.com/bar/baz.zip?token=a&b=c"
    ));

    assert!(!is_trusted_github_url("http://github.com/Alx16546/winux/releases"));
    assert!(!is_trusted_github_url("https://evil.example/Alx16546/winux.zip"));
    assert!(!is_trusted_github_url("https://github.com/OtherUser/winux/releases"));
    assert!(!is_trusted_github_url("https://github.com/Alx16546/winux/releases' ; whoami"));
    assert!(!is_trusted_github_url(""));

    // Single release object selects Windows zip over generic zip and summarizes markdown notes.
    let single = json!({
        "tag_name": "v1.3.7",
        "name": "Winux alpha 1.3.7",
        "draft": false,
        "html_url": "https://github.com/Alx16546/winux/releases/tag/v1.3.7",
        "body": "## Winux alpha 1.3.7\n\n**Mejora** el inicio automático y las animaciones.\n",
        "published_at": "2026-12-31T18:00:00Z",
        "assets": [
            {
                "name": "source-extra.zip",
                "browser_download_url": "https://github.com/Alx16546/winux/releases/download/v1.3.7/source-extra.zip",
                "size": 100
            },
            {
                "name": "Winux-v1.3.7-Windows-x64.zip",
                "browser_download_url": "https://github.com/Alx16546/winux/releases/download/v1.3.7/Winux-v1.3.7-Windows-x64.zip",
                "size": 8123456
            }
        ]
    });
    let info = parse_release_json(&single).expect("valid release");
    assert_eq!(info.tag_name, "v1.3.7");
    assert_eq!(info.display_version, "alpha 1.3.7");
    assert_eq!(
        info.asset_name.as_deref(),
        Some("Winux-v1.3.7-Windows-x64.zip")
    );
    assert_eq!(info.asset_size_bytes, Some(8_123_456));
    assert!(info.notes_summary.contains("Mejora el inicio automático"));

    match evaluate_release("1.3.6", info.clone(), "10:15".to_string()) {
        UpdateStatus::UpdateAvailable(r) => assert_eq!(r.tag_name, "v1.3.7"),
        other => panic!("expected UpdateAvailable, got {other:?}"),
    }
    match evaluate_release("1.3.7", info, "10:15".to_string()) {
        UpdateStatus::UpToDate {
            latest_tag,
            checked_at,
        } => {
            assert_eq!(latest_tag, "alpha 1.3.7");
            assert_eq!(checked_at, "10:15");
        }
        other => panic!("expected UpToDate, got {other:?}"),
    }

    // Array ignores drafts and selects highest SemVer release; drops untrusted asset URL.
    let list = json!([
        {
            "tag_name": "v2.0.0",
            "draft": true,
            "html_url": "https://github.com/Alx16546/winux/releases/tag/v2.0.0",
            "assets": []
        },
        {
            "tag_name": "v1.3.6",
            "draft": false,
            "html_url": "https://github.com/Alx16546/winux/releases/tag/v1.3.6",
            "assets": []
        },
        {
            "tag_name": "v1.4.2",
            "draft": false,
            "html_url": "https://github.com/Alx16546/winux/releases/tag/v1.4.2",
            "assets": [
                {
                    "name": "Winux-v1.4.2-Windows-x64.zip",
                    "browser_download_url": "https://evil.example/payload.zip",
                    "size": 999
                }
            ]
        }
    ]);
    let picked = parse_release_json(&list).expect("must pick non-draft highest release");
    assert_eq!(picked.tag_name, "v1.4.2");
    assert!(picked.download_url.is_none());

    // Untrusted html_url rejects release entirely.
    let evil = json!({
        "tag_name": "v9.9.9",
        "draft": false,
        "html_url": "https://evil.example/fake",
        "assets": []
    });
    assert!(parse_release_json(&evil).is_none());
}

#[test]
fn startup_command_and_windows_update_script_generation() {
    assert_eq!(
        build_startup_command(r"C:\Apps\Winux\Winux.exe", false),
        "\"C:\\Apps\\Winux\\Winux.exe\" --autostart"
    );
    assert_eq!(
        build_startup_command(r"C:\Apps\Winux\Winux.exe", true),
        "\"C:\\Apps\\Winux\\Winux.exe\" --autostart --minimized"
    );

    let script = build_windows_update_script(
        4242,
        r"C:\Temp\100%\Winux.exe",
        r"C:\Program Files\Winux\Winux.exe",
        Some(r"C:\Temp\100%\LEEME.txt"),
        Some(r"C:\Program Files\Winux\LEEME.txt"),
        r"C:\Temp\100%",
    );
    assert!(script.contains("\r\n"), "Windows batch script must use CRLF");
    assert!(script.contains("chcp 65001 >nul"));
    assert!(script.contains("PID=4242"));
    assert!(script.contains("tasklist /FI \"PID eq %PID%\""));
    assert!(script.contains("C:\\Temp\\100%%\\Winux.exe"));
    assert!(script.contains("C:\\Program Files\\Winux\\Winux.exe"));
    assert!(script.contains("copy /Y \"C:\\Temp\\100%%\\LEEME.txt\" \"C:\\Program Files\\Winux\\LEEME.txt\""));
    assert!(script.contains("start \"\" \"C:\\Program Files\\Winux\\Winux.exe\""));
    assert!(script.contains("rmdir /S /Q \"C:\\Temp\\100%%\""));
}
