use super::{tests::rule, *};
use crate::{
    clipboard::{ClipboardPayload, TextPayload},
    testing::{block_on, Fixture},
};
use serde_json::json;

fn builtin(kind: Detector) -> CustomRule {
    effective_rules(&[])
        .into_iter()
        .find(|r| r.builtin == Some(kind))
        .unwrap()
}

#[test]
fn identifiers_are_whole_ascii_segments_with_configurable_bounds() {
    let mut r = builtin(Detector::UserId);
    for s in [
        "USER-20260101",
        "admin-001",
        "ABC123-DEF456",
        "AB-123-CD",
        "user001",
    ] {
        assert!(Detector::UserId.matches(s, &r), "{s}");
    }
    for s in [
        "",
        "hello",
        "123",
        "--",
        "-A12",
        "A12-",
        "a--5",
        "id_01",
        "号001",
        "see AB-12",
        "AB-12\n",
        "AB-12 ",
    ] {
        assert!(!Detector::UserId.matches(s, &r), "{s}");
    }
    r.id_options = IdOptions {
        min: 4,
        max: 5,
        letter: false,
        digit: false,
        dash: true,
    };
    for (s, expected) in [
        ("A-B", false),
        ("A-BC", true),
        ("12-34", true),
        ("ABC-12", false),
        ("ABC1", false),
    ] {
        assert_eq!(Detector::UserId.matches(s, &r), expected);
    }
    r.id_options.max = 3;
    assert_eq!(validate_rules(&[r]), Err(RuleError::Length));
}

#[test]
fn catalog_is_unique_and_individual_detectors_match() {
    use Detector::*;
    let examples = [
        (Uuid, "F81d4fae-7dec-11d0-a765-00a0c91e6bf6"),
        (Json, "[1, {\"ok\":true}]"),
        (Sql, "SELECT id FROM t"),
        (Command, "git status"),
        (Stack, "Error: bad\n    at main (src.js:1:2)"),
        (Log, "2026-10-09 [INFO] start\n2026-10-09 [ERROR] end"),
        (Markdown, "## Title\n**bold**"),
        (Code, "const x=1;"),
        (Url, "https://example.org/a"),
        (Email, "a+b@example.org"),
        (Ip, "2001:db8::1"),
        (Domain, "dev.example.org"),
        (WindowsPath, r"C:\Users\测试\a b.txt"),
        (MacPath, "/Users/demo/a"),
        (DateTime, "2026-12-29 09:30:45"),
        (Commit, "f86f3bb"),
        (Base64, "SGVsbG8gV29ybGQhIEhlbGxvIFdvcmxkIQ=="),
        (UserId, "ABC-123"),
        (Digits, "123456"),
        (Letters, "abcdef"),
        (Mixed, "abc123"),
        (Snake, "http_server"),
        (Camel, "getUserName"),
        (Kebab, "http-server"),
        (Branch, "feature/AB-123"),
        (Config, "PORT=8080"),
        (RelativePath, "../app/main.rs"),
        (Port, "localhost:8080"),
        (Regex, r"^ID-\d+$"),
        (Text, "第一行\nEnglish 🦀"),
    ];
    let rules = effective_rules(&[]);
    assert_eq!(examples.len(), rules.len());
    validate_rules(&rules).unwrap();
    let engine = CompiledRules::new(&rules);
    assert!(engine.decision("").is_none());
    assert!(engine.decision("  \n").is_none());
    for (kind, s) in examples {
        assert!(kind.matches(s, &builtin(kind)), "{kind:?}: {s}");
        if kind != Mixed {
            assert_eq!(engine.decision(s).unwrap().builtin, Some(kind), "{s}");
        }
    }
    for s in [
        "普通文本",
        "English sentence.",
        "一段 mixed 中文",
        "two lines\nhere 🦀",
    ] {
        assert_eq!(engine.decision(s).unwrap().builtin, Some(Text));
    }
    for (kind, s) in [
        (Uuid, "abcd-001"),
        (Domain, "name..com"),
        (Commit, "1234567"),
        (Base64, "abcd1234"),
        (Ip, "999.2.3.4"),
        (DateTime, "2025-02-29"),
    ] {
        assert!(!kind.matches(s, &builtin(kind)));
    }
}

#[test]
fn code_needs_correlated_syntax_not_isolated_punctuation() {
    let r = builtin(Detector::Code);
    for s in [
        "const f = (x) => x+1;",
        "export const View = () => <div>{name}</div>;",
        "let name: string = 'a';",
        "<template><p>{{ value }}</p></template>",
        "<div>test</div>",
        ".a { color: red; }",
        "$c:red; .a { color:$c; }",
        "<?xml version=\"1.0\"?><a/>",
        "name: demo\nport: 8090",
        "public class Demo {}",
        "def f(x):\n    return x",
        "package main\nfunc main() {}",
        "fn main() { println!(\"hi\"); }",
        "#include <stdio.h>",
        "std::cout << x;",
        "Console.WriteLine(1);",
        "#!/bin/sh\necho hello",
        "$value = 42",
        "Get-Process | Where-Object { $_.Id }",
        "@echo off\ndir",
        "print('ok')",
        r#"{"ok":true}"#,
        "SELECT x FROM items",
    ] {
        assert!(Detector::Code.matches(s, &r), "{s}");
    }
    for s in [
        ";",
        "()",
        "hello (world);",
        "const",
        "这里有花括号 {}",
        "please select a file",
    ] {
        assert!(!Detector::Code.matches(s, &r), "{s}");
    }
}

#[test]
fn json_sql_and_commands_use_structure_and_boundaries() {
    let json = builtin(Detector::Json);
    for s in [r#"{"data":[1,true]}"#, " {\n \"code\": 200\n} ", "[]"] {
        assert!(Detector::Json.matches(s, &json));
    }
    for s in ["{hello}", "[1,]", r#"{"a":"\x"}"#, "a {} b", "null"] {
        assert!(!Detector::Json.matches(s, &json));
    }
    let sql = builtin(Detector::Sql);
    for s in [
        "/* report */\n-- x\nSELECT a\nFROM items",
        "INSERT INTO t VALUES(1)",
        "update t set x=1",
        "DELETE FROM t",
        "CREATE TABLE a (x int)",
        "ALTER TABLE a DROP COLUMN x",
        "DROP TABLE a",
        "WITH q AS (SELECT 1) SELECT * FROM q",
    ] {
        assert!(Detector::Sql.matches(s, &sql), "{s}");
    }
    for s in [
        "SELECT",
        "Please update the file",
        "drop this",
        "select a file",
        "-- SELECT 1",
    ] {
        assert!(!Detector::Sql.matches(s, &sql));
    }
    let mut r = builtin(Detector::Command);
    r.pattern.push_str(" mytool");
    for name in r.pattern.split_whitespace() {
        assert!(Detector::Command.matches(&format!("{name}\t--help"), &r));
    }
    for s in [
        "github",
        "git-clone",
        "git.exe",
        "npmjs",
        "mytooling",
        "a git commit",
    ] {
        assert!(!Detector::Command.matches(s, &r));
    }
}

#[test]
fn literals_are_not_regexes_and_do_not_clip_unicode() {
    for (mode, s) in [
        (MatchMode::Exact, "中."),
        (MatchMode::Prefix, "中.🦀"),
        (MatchMode::Suffix, "字中."),
        (MatchMode::Contains, "🦀中.文"),
    ] {
        let mut r = rule("中.", RuleAction::Snippet);
        r.mode = mode;
        let engine = CompiledRules::new(&[r]);
        assert!(engine.matches(RuleAction::Snippet, s));
        assert!(!engine.matches(RuleAction::Snippet, "中文"));
        assert_eq!(
            &s[engine.spans(RuleAction::Snippet, s).next().unwrap().0],
            "中."
        );
    }
    let r = rule(r"^a+", RuleAction::Ignore);
    let text = "a".repeat(REGEX_INPUT_LIMIT + 1);
    assert!(!CompiledRules::new(std::slice::from_ref(&r)).matches(RuleAction::Ignore, &text));
    assert_eq!(
        test_rule(&Clipboard::default(), &r, &text).unwrap().status,
        RuleMatch::OverBudget
    );
    assert!(!Detector::Letters.matches(&text, &builtin(Detector::Letters)));
    assert_eq!(
        validate_rules(&[rule("(?<=x)y", RuleAction::Ignore)]),
        Err(RuleError::Invalid)
    );
}

#[test]
fn first_hit_is_stable_and_exclusions_short_circuit_only_after_last_ignore() {
    let mut allow = rule("^AB-", RuleAction::Include);
    let mut deny = rule("[0-9]", RuleAction::Ignore);
    deny.id = "deny".into();
    let mut text = builtin(Detector::Text);
    text.priority = 0;
    for (first, second, excluded) in [
        (allow.clone(), deny.clone(), false),
        (deny.clone(), allow.clone(), true),
    ] {
        let engine = CompiledRules::new(&[text.clone(), first, second]);
        assert_eq!(engine.matches(RuleAction::Ignore, "AB-12"), excluded);
        assert_eq!(
            engine.decision("AB-12").unwrap().action == RuleAction::Ignore,
            excluded
        );
        assert!(engine.matches(RuleAction::Ignore, "456"));
    }
    allow.priority = 1;
    let mut settings = Clipboard {
        custom_rules: vec![deny, allow.clone()],
        ..Default::default()
    };
    settings.sensitive.collect_secrets = false;
    let mut sensitive = rule("AB-12", RuleAction::Sensitive);
    sensitive.id = "secret".into();
    let tested = test_rule(&settings, &sensitive, "AB-12").unwrap();
    assert_eq!(tested.status, RuleMatch::Hit);
    assert_eq!(tested.result, CaptureResult::SecretBlocked);
    assert_eq!(tested.decision, Some(allow));
    assert!(!test_rule(&settings, &sensitive, "")
        .unwrap()
        .result
        .collects());
}

#[test]
fn disabled_entries_are_absent_and_only_changed_patterns_are_compiled() {
    let mut cfg = Clipboard {
        custom_rules: vec![rule("abc", RuleAction::Ignore)],
        ..Default::default()
    };
    let before = cfg.clone();
    cfg.custom_rules[0].priority = 1;
    cfg.rule_cache = RuleCache::prepare(&cfg, Some(&before)).unwrap();
    assert!(Arc::ptr_eq(
        &before.compiled_rules().entries[0].pattern,
        &cfg.compiled_rules().entries[0].pattern
    ));
    cfg.custom_rules[0].enabled = false;
    cfg.custom_rules[0].pattern = "[".into();
    validate_rules(&cfg.custom_rules).unwrap();
    RuleCache::prepare(&cfg, Some(&before)).unwrap();
    cfg.rule_cache = RuleCache::prepare(&cfg, None).unwrap();
    assert_eq!(cfg.compiled_rules().entries.len(), CATALOG.len());
    assert!(!cfg.compiled_rules().matches(RuleAction::Ignore, "abc"));
    cfg.custom_rules[0].enabled = true;
    assert!(validate_rules(&cfg.custom_rules).is_err());
    assert!(RuleCache::prepare(&cfg, None).is_err());
}

#[test]
fn live_update_rejection_restart_and_reset_preserve_history() -> anyhow::Result<()> {
    let f = Fixture::new();
    f.write_settings(r#"{"clipboard":{"customRules":[{"id":"r","name":"old","pattern":"(?<=AB-)12","action":"ignore"}]}}"#);
    let core = f.start();
    let payload = ClipboardPayload::Text(TextPayload {
        text: "AB-12".into(),
        html: None,
        rtf: None,
    });
    assert!(core.build_item(&payload)?.is_none());
    let mut r = builtin(Detector::UserId);
    r.action = RuleAction::Ignore;
    let patch = |r: &CustomRule| json!({"clipboard":{"customRules":[r]}});
    assert!(!test_rule(&core.settings().clipboard, &r, "AB-12")
        .unwrap()
        .result
        .collects());
    assert_eq!(block_on(core.list_items(Default::default()))?.total, 0);
    r.enabled = false;
    block_on(core.update_settings(patch(&r)))?;
    let item = core.build_item(&payload)?.unwrap();
    block_on(core.store_item(item, None))?;
    r.enabled = true;
    let tmp = f.paths.config_dir()?.join("settings.json.tmp");
    std::fs::create_dir(&tmp)?;
    assert!(block_on(core.update_settings(patch(&r))).is_err());
    assert!(core.build_item(&payload)?.is_some());
    std::fs::remove_dir(tmp)?;
    block_on(core.update_settings(patch(&r)))?;
    assert!(core.build_item(&payload)?.is_none());
    block_on(core.shutdown())?;
    drop(core);
    let core = f.start();
    assert!(core.build_item(&payload)?.is_none());
    assert_eq!(block_on(core.list_items(Default::default()))?.total, 1);
    block_on(core.update_settings(json!({"clipboard":{"customRules":[]}})))?;
    assert!(core.build_item(&payload)?.is_some());
    block_on(core.shutdown())?;
    Ok(())
}

/// 隔离测量正则编译和未命中扫描；不依赖真实设置和剪贴板，不在普通测试中施加耗时阈值。
#[test]
#[ignore = "manual release profiling"]
fn profile_lite_rules() {
    use std::{hint::black_box, time::Instant};
    for count in [0, 10, 50, 100] {
        let rules: Vec<_> = (0..count)
            .map(|i| {
                let mut entry = rule(&format!(r"ID-{i}-[0-9]+"), RuleAction::Ignore);
                entry.id = format!("bench-{i}");
                entry.mode = MatchMode::Regex;
                entry
            })
            .collect();
        let mut samples = Vec::new();
        for _ in 0..3 {
            let start = Instant::now();
            let compiled = CompiledRules::build(rules.clone(), None).unwrap();
            let build = start.elapsed();
            let scan = Instant::now();
            for _ in 0..10000 {
                black_box(compiled.matches(
                    RuleAction::Ignore,
                    black_box("example clipboard text 12345"),
                ));
            }
            samples.push((build.as_micros(), scan.elapsed().as_nanos() / 10000));
        }
        eprintln!("rules={count} (compile_us, miss_ns)={samples:?}");
    }
}

/// UTF-8 按字节构造阈值两侧的合法 JSON、代码或日志，不截断多字节字符。
fn sized(prefix: &str, suffix: &str, bytes: usize) -> String {
    format!(
        "{prefix}{}{suffix}",
        "x".repeat(bytes - prefix.len() - suffix.len())
    )
}

#[test]
fn rule_test_and_real_ingest_agree_at_all_budgets() -> anyhow::Result<()> {
    let fixture = Fixture::new();
    let core = fixture.start();
    let plain = |s: String| {
        ClipboardPayload::Text(TextPayload {
            text: s,
            html: None,
            rtf: None,
        })
    };
    for (threshold, mut r, start, end) in [
        (
            detect::STRUCTURED_LIMIT,
            builtin(Detector::Json),
            r#"{"中文":""#,
            r#""}"#,
        ),
        (
            REGEX_INPUT_LIMIT,
            rule("END$", RuleAction::Ignore),
            "const 中文 = ",
            "; // END",
        ),
    ] {
        for action in [RuleAction::Ignore, RuleAction::Sensitive] {
            r.action = action;
            for enabled in [true, false] {
                r.enabled = enabled;
                block_on(core.update_settings(
                    json!({"clipboard":{"customRules":[r],"sensitive":{"collectSecrets":true}}}),
                ))?;
                for bytes in [threshold - 1, threshold, threshold + 1] {
                    let text = sized(start, end, bytes);
                    let tested = test_rule(&core.settings().clipboard, &r, &text).unwrap();
                    let item = core.build_item(&plain(text))?;
                    assert_eq!(tested.result.collects(), item.is_some());
                    if !enabled {
                        assert_eq!(tested.status, RuleMatch::Disabled);
                        assert_eq!(tested.result, CaptureResult::Include);
                    } else if bytes > threshold {
                        assert_eq!(tested.status, RuleMatch::OverBudget);
                        assert_eq!(tested.result, CaptureResult::Protect);
                    } else {
                        assert_eq!(tested.status, RuleMatch::Hit);
                        assert_eq!(
                            item.is_some_and(|i| i.is_sensitive),
                            action == RuleAction::Sensitive
                        );
                    }
                }
            }
        }
    }
    let rule = builtin(Detector::Log);
    let limit = 4 * REGEX_INPUT_LIMIT;
    for size in [limit - 1, limit, limit + 1, 10 * REGEX_INPUT_LIMIT] {
        let text = sized("[INFO] 🦀\n[ERROR] ", "\r\n", size);
        let tested = test_rule(&core.settings().clipboard, &rule, &text).unwrap();
        assert_eq!(tested.status, RuleMatch::OverBudget);
        assert_eq!(tested.result.collects(), size <= limit);
        assert_eq!(
            core.build_item(&plain(text.clone()))?
                .map(|item| item.content),
            (size <= limit).then_some(text)
        );
    }
    assert_eq!(
        test_rule(
            &Clipboard::default(),
            &rule,
            &"x".repeat(10 * REGEX_INPUT_LIMIT + 1)
        ),
        Err(RuleError::TestLimit)
    );
    block_on(core.shutdown())?;
    Ok(())
}

#[test]
fn unresolved_exclusion_does_not_override_an_earlier_explicit_include() {
    let mut allow = rule("prefix", RuleAction::Include);
    allow.mode = MatchMode::Prefix;
    allow.priority = 1;
    let mut deny = rule("suffix", RuleAction::Ignore);
    deny.id = "deny".into();
    let cfg = Clipboard {
        custom_rules: vec![allow],
        ..Default::default()
    };
    let s = sized("prefix", "suffix", REGEX_INPUT_LIMIT + 1);
    let tested = test_rule(&cfg, &deny, &s).unwrap();
    assert_eq!(tested.status, RuleMatch::OverBudget);
    assert_eq!(tested.result, CaptureResult::Include);
    deny.action = RuleAction::Sensitive;
    assert_eq!(
        test_rule(&cfg, &deny, &s).unwrap().result,
        CaptureResult::Protect
    );
    deny.pattern = "[".into();
    assert_eq!(test_rule(&cfg, &deny, &s), Err(RuleError::Invalid));
    deny.enabled = false;
    assert_eq!(
        test_rule(&cfg, &deny, &s).unwrap().status,
        RuleMatch::Disabled
    );
}
