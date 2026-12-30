# Changelog

All notable changes to the official Paymos Rust SDK are documented here.

## [Unreleased]

## [2.1.1] - 2026-12-30

- fix(plugins,release): unblock WISECP autorelease, restore php-sdk PHP 7.4 compat, and fix MCP/Rust/PrestaShop/Magento2 CI
- fix(plugins,sdks): harden webhook env parity, retry storms, SSRF, redirects & release scripts (Waves 3-10)

## [2.1.0] - 2026-12-27

- fix(rust-sdk): add backticks around ProblemDetails in test doc comment for clippy::doc_markdown
- fix(merchant-api,sdks): close estimate platform-address oracle, add 429 no-store, fix SDK release gates and stale MCP counts
- feat(merchant-api): add discovery, rates, payout estimate/controls, project payment window, SDK/MCP/docs/Elsa parity

## [2.0.2] - 2026-12-09

- fix(publicweb,backup,plugins): fix /compare client server_only_import, bump local backup restore tmpfs, rustfmt rust-sdk, and fix mcp npm audit
- fix(wave4b1): connect poll recovery, SDK redirect/HTTPS/cursor-cycle guards, release provenance & ops docs (BUG-1180, BUG-1215, BUG-1216, BUG-1226)

## [2.0.1] - 2026-11-28

- fix(rust-sdk): reject products[].quantity outside 1..i32::MAX
- docs(plugins): add 6-language READMEs (EN/zh-CN/ru/es/de/tr) and YouTube walkthrough previews across all 25 Paymos-labs repos

### Fixed
- `invoices().create()` refuses `products[].quantity` of 0 or above 2147483647 with `Error::InvalidArgument` before the request, instead of sending a quantity the server rejects with 400. `InvoiceProduct.quantity` stays `u32`.

## [2.0.0] - 2026-11-20

- feat(sdk)!: release Rust SDK 2.0.0 with invoice products support
- refactor(checkout): remove product images from invoice products
- docs(sdk,drupal): document invoice products[] and update OpenAPI snapshot
- feat(sdk): bump Rust SDK to 2.0.0 with invoice products (8.1)
- feat(sdk): add products wire conformance fixtures (7.1)

## [1.5.1] - 2026-11-13

- fix(plugins,publicweb): SDK webhook credit recipes, CMS recovery, redirects and CSP logs (audit 2026-11-13)

## [1.5.0] - 2026-11-10

- fix(rust-sdk): satisfy formatting checks for fee percent
- feat(notifications): rewrite all 71 email and 52 Telegram RU templates, lifecycle series, and R01-R34 audit fixes
- docs(sdk): backfill published mirror changelogs across SDKs and MCP

## [1.4.4] - 2026-11-03

- fix(rust-sdk,qa): resolve clippy assert_is_empty in refunds tests and record Adobe v1.7.0 / WHMCS v1.5.4 submissions

- **403 is no longer reported as an authentication failure.** `ApiErrorKind::Permission` is a new variant beside `Authentication`. The enum is `#[non_exhaustive]`, so an existing `match` still compiles.
- **Base URL must use HTTPS.** Plain HTTP is accepted only against a loopback host, which is what a local integration test points at. The API secret signs every request, so a plaintext base URL put that credential on the wire.

## [1.4.3] - 2026-11-03

- fix(plugins): update php-sdk pin in PrestaShop/Drupal CI and fix clippy struct_field_names in Rust SDK

- **403 is no longer reported as an authentication failure.** `ApiErrorKind::Permission` is a new variant beside `Authentication`. The enum is `#[non_exhaustive]`, so an existing `match` still compiles.
- **Base URL must use HTTPS.** Plain HTTP is accepted only against a loopback host, which is what a local integration test points at. The API secret signs every request, so a plaintext base URL put that credential on the wire.

## [1.4.2] - 2026-11-03

- fix(sdk): resolve preflight lint and conformance vector count for autorelease
- wip: snapshot shared working tree before merging main
- fix(merge): keep both sides for 126 conflicting files (union / semantic JSON merge); Balance.razor keeps ClickToCopy ID column
- wip(refunds): merchant refund plugin work (CMS adapters, PHP SDK, tests) - unverified WIP snapshot

- **403 is no longer reported as an authentication failure.** `ApiErrorKind::Permission` is a new variant beside `Authentication`. The enum is `#[non_exhaustive]`, so an existing `match` still compiles.
- **Base URL must use HTTPS.** Plain HTTP is accepted only against a loopback host, which is what a local integration test points at. The API secret signs every request, so a plaintext base URL put that credential on the wire.

## [1.4.1] - 2026-11-01

- refactor(invoices): remove the multiple-payment toggle

- **403 is no longer reported as an authentication failure.** `ApiErrorKind::Permission` is a new variant beside `Authentication`. The enum is `#[non_exhaustive]`, so an existing `match` still compiles.
- **Base URL must use HTTPS.** Plain HTTP is accepted only against a loopback host, which is what a local integration test points at. The API secret signs every request, so a plaintext base URL put that credential on the wire.

## [1.4.0] - 2026-10-29

- fix(sdk): preserve current refund contracts in TON conformance
- fix(ton): return friendly addresses with existing webhook schema
- feat(sdk-rust): add refund create, get, list and sandbox completion

- **403 is no longer reported as an authentication failure.** `ApiErrorKind::Permission` is a new variant beside `Authentication`. The enum is `#[non_exhaustive]`, so an existing `match` still compiles.
- **Base URL must use HTTPS.** Plain HTTP is accepted only against a loopback host, which is what a local integration test points at. The API secret signs every request, so a plaintext base URL put that credential on the wire.

## [1.3.0] - 2026-10-14

- Make the SDK CI tier green
- Fix invoice-late-payment audit findings (tasks 4.1-4.8)
- feat(invoices): accept full late payments without reopening invoices

- **403 is no longer reported as an authentication failure.** `ApiErrorKind::Permission` is a new variant beside `Authentication`. The enum is `#[non_exhaustive]`, so an existing `match` still compiles.
- **Base URL must use HTTPS.** Plain HTTP is accepted only against a loopback host, which is what a local integration test points at. The API secret signs every request, so a plaintext base URL put that credential on the wire.

## [1.2.1] - 2026-09-13

- fix(sdk-conformance): восемь копий контракта разошлись с каноном — 403 снова permission
- fix(sdk): HTTPS обязателен, а 403 перестал притворяться ошибкой ключа

- **403 is no longer reported as an authentication failure.** `ApiErrorKind::Permission` is a new variant beside `Authentication`. The enum is `#[non_exhaustive]`, so an existing `match` still compiles.
- **Base URL must use HTTPS.** Plain HTTP is accepted only against a loopback host, which is what a local integration test points at. The API secret signs every request, so a plaintext base URL put that credential on the wire.

## [1.2.0] - 2026-08-28

- release: the changelog rot had a cause, and it was not the one I named
- docs(sdk): the READMEs say static wallets, not payment channels
- feat(sdk): payment-channel webhooks and the flow in every README
- feat(rust-sdk): payment channels, and a feed reader that cannot stop early
- feat(sdk-conformance): declare the payment-channel operations
- docs(api): pin the empty-body signing rule and fix the published POST vector

## [1.1.0] - 2026-08-02

- fix(ecosystem): recover SDK releases
- feat(docs): make the developer surface consumable by LLM agents
- fix: align SDK problem details semantics

## [1.0.0] - 2026-07-12

- Initial async Merchant API client.
- Complete invoice, withdrawal, balance, and server-time resource surface.
- Byte-exact HMAC signing, bounded cursor pagination, safe retries, structured errors, and webhook verification.

