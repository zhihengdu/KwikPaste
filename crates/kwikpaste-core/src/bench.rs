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
