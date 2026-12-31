//! 只用临时目录与合成数据，手动运行，不碰系统剪贴板。
use crate::{
    clipboard::{
        rules::{tests::rule, CompiledRules, RuleAction},
        ClipboardPayload, TextPayload,
    },
    db::models::ClipboardItemQuery,
    testing::{block_on, Fixture},
};
use std::{hint::black_box, time::Instant};

/// 稳态重复采样，单位为微秒。
fn sample(label: &str, n: usize, mut f: impl FnMut(usize)) {
    let mut times = Vec::new();
    for i in 0..n + 10 {
        let start = Instant::now();
        f(i);
        if i >= 10 {
            times.push(start.elapsed().as_secs_f64() * 1e6);
        }
    }
    times.sort_by(f64::total_cmp);
    println!(
        "{label} p50={:.3} p95={:.3} max={:.3} us",
        times[n / 2],
        times[n * 95 / 100],
        times[n - 1]
    );
}

#[test]
#[ignore = "synthetic performance benchmark"]
fn lite_benchmark() {
    for n in [0, 10, 50, 100] {
        if n > crate::clipboard::rules::MAX_CUSTOM_RULES {
            continue;
        }
        let rules = (0..n)
            .map(|i| {
                let mut r = rule(&format!(r"token{i}-[0-9]+"), RuleAction::Ignore);
                r.id = i.to_string();
                r
            })
            .collect::<Vec<_>>();
        let engine = CompiledRules::new(&rules);
        sample(&format!("regex miss {n}"), 1000, |_| {
            black_box(engine.matches(
                RuleAction::Ignore,
                black_box("合成文本 TEST-20260101 hello world"),
            ));
        });
    }
    let fixture = Fixture::new();
    let core = fixture.start();
    let pool = block_on(core.0.db.pool());
    let mut from = 1;
    for n in [1000, 10000, 50000] {
        fixture.runtime.handle().block_on(sqlx::query("WITH RECURSIVE n(x) AS (VALUES(?) UNION ALL SELECT x+1 FROM n WHERE x<?) INSERT INTO clipboard_items(id,kind,content,search_text,content_hash,platform,created_at,updated_at) SELECT printf('fixture-%d',x),'text',printf('text-%d',x),CASE WHEN x%100=0 THEN 'needle' ELSE 'example' END,printf('hash-%d',x),'windows','2026-10-09T00:00:00Z','2026-10-09T00:00:00Z' FROM n").bind(from).bind(n).execute(&pool)).unwrap();
        from = n + 1;
        let q = ClipboardItemQuery {
            keyword: Some("needle".into()),
            ..Default::default()
        };
        sample(&format!("list {n}"), 100, |_| {
            let page = block_on(core.list_items(q.clone())).unwrap();
            assert_eq!(page.total, n / 100);
        });
        for (label, query) in [
            (
                "short",
                ClipboardItemQuery {
                    keyword: Some("ee".into()),
                    ..Default::default()
                },
            ),
            (
                "deep",
                ClipboardItemQuery {
                    offset: n - 30,
                    limit: 30,
                    ..Default::default()
                },
            ),
        ] {
            sample(&format!("{label} {n}"), 100, |_| {
                let page = block_on(core.list_items(query.clone())).unwrap();
                assert_eq!(page.total, if label == "short" { n / 100 } else { n });
            });
        }
        sample(&format!("store {n}"), 100, |i| {
            let item = core
                .build_item(&ClipboardPayload::Text(TextPayload {
                    text: format!("synthetic record {n}-{i}"),
                    html: None,
                    rtf: None,
                }))
                .unwrap()
                .unwrap();
            block_on(core.store_item(item, None)).unwrap();
        });
        fixture
            .runtime
            .handle()
            .block_on(
                sqlx::query("DELETE FROM clipboard_items WHERE id NOT LIKE 'fixture-%'")
                    .execute(&pool),
            )
            .unwrap();
    }
    block_on(core.shutdown()).unwrap();
}

/// 真正经过 sqlx 的列表、预览、正文读取；每种语言只保留当前一条合成记录。
#[test]
#[ignore = "synthetic large-text regression and timing benchmark"]
fn profile_large_text() {
    let fixture = Fixture::new();
    let core = fixture.start();
    block_on(core.update_settings(serde_json::json!({
        "clipboard": {"capture": {"maxTextMb": 0}}
    })))
    .unwrap();
    let pool = block_on(core.0.db.pool());
    let samples = [
        ("Vue", "<template><div>{{ 名字 }}</div></template>\n<script setup>const 名字 = '🌲';</script>\n"),
        ("JavaScript", "function sum(a, b) { return a + b; }\n"),
        ("TypeScript", "interface Entry { name: string; value: number }\n"),
        ("HTML", "<article><h1>合成文档</h1><p>Hello 🌲</p></article>\n"),
        ("CSS", ".panel { display: grid; padding: 1rem; }\n"),
        ("SQL", "SELECT name, value FROM entries WHERE value > 1;\n"),
        ("Java", "public class Example { public String name = \"演示\"; }\n"),
        ("JSON", "{\"name\":\"合成\",\"values\":[true,false,null]}\n"),
        ("XML", "<entry><name>合成</name><value>example</value></entry>\n"),
        ("Log", "INFO synthetic operation completed successfully\n"),
        ("Chinese", "中文合成文本，保留缩进、换行与 Unicode。🌲\n"),
        ("SingleLine", "const example = 'synthetic text'; "),
    ];
    println!("language,bytes,list_ms,old_preview_ms,new_preview_ms");
    for (language, sample) in samples {
        for bytes in [
            1024_usize,
            10 * 1024,
            100 * 1024,
            1024 * 1024,
            5 * 1024 * 1024,
            10 * 1024 * 1024,
        ] {
            let mut text = sample.repeat(bytes.div_ceil(sample.len()));
            let mut end = bytes;
            while !text.is_char_boundary(end) {
                end -= 1;
            }
            text.truncate(end);
            let payload = ClipboardPayload::Text(TextPayload {
                text,
                html: None,
                rtf: None,
            });
            let item = core.build_item(&payload).unwrap().unwrap();
            block_on(core.store_item(item.clone(), None)).unwrap();
            let start = Instant::now();
            let page = block_on(core.list_items(ClipboardItemQuery::default())).unwrap();
            let list_ms = start.elapsed().as_secs_f64() * 1000.;
            assert!(page.list[0].item.content.is_empty());
            let start = Instant::now();
            let (old, _) = block_on(async {
                tokio::try_join!(
                    core.preview_payload(&item.id),
                    core.preview_metrics(&item.id)
                )
            })
            .unwrap();
            let old_ms = start.elapsed().as_secs_f64() * 1000.;
            let start = Instant::now();
            let (new, _) = block_on(core.preview_with_metrics(&item.id))
                .unwrap()
                .unwrap();
            let new_ms = start.elapsed().as_secs_f64() * 1000.;
            assert_eq!(old.unwrap().text, new.text);
            assert_eq!(
                block_on(core.find_item(&item.id)).unwrap().unwrap().content,
                item.content
            );
            println!("{language},{end},{list_ms:.3},{old_ms:.3},{new_ms:.3}");
            fixture
                .runtime
                .handle()
                .block_on(sqlx::query("DELETE FROM clipboard_items").execute(&pool))
                .unwrap();
        }
    }
    block_on(core.shutdown()).unwrap();
}

/// 测量收录时同时存活的三个 String 缓冲区，不把容量之和当作进程峰值。
#[test]
#[ignore = "synthetic owned string capacity probe"]
fn profile_text_buffers() {
    let fixture = Fixture::new();
    let core = fixture.start();
    for len in [1024, 256 * 1024, 1024 * 1024, 4 * 1024 * 1024] {
        let text = "x".repeat(len);
        let (ptr, capacity) = (text.as_ptr(), text.capacity());
        let payload = ClipboardPayload::Text(TextPayload {
            text,
            html: None,
            rtf: None,
        });
        let settings = core.settings().clipboard;
        let item = crate::clipboard::build_captured_item(
            &core.0.images,
            std::borrow::Cow::Owned(payload),
            &settings.capture,
            &settings.sensitive,
            false,
            settings.compiled_rules(),
        )
        .unwrap()
        .unwrap();
        let search = item.search_text.as_ref().unwrap();
        assert_eq!(item.content, *search);
        let moved = item.content.as_ptr() == ptr || search.as_ptr() == ptr;
        assert!(moved);
        println!(
            "text bytes={len} input={capacity} content={} search={} reused={moved}",
            item.content.capacity(),
            search.capacity()
        );
    }
    block_on(core.shutdown()).unwrap();
}
