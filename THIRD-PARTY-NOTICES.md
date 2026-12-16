# Sticky Memo 제3자 라이선스 고지

Sticky Memo 바이너리와 포터블 배포판에 포함된 주요 제3자 구성 요소의 라이선스를 안내합니다.
배포판 루트에 `LICENSE-MIT`와 `LICENSE-APACHE`를 함께 제공합니다.

## GPUI Kit 및 GPUI Kit Assets

[GPUI Kit 및 GPUI Kit Assets](https://github.com/longbridge/gpui-kit)는 Apache License 2.0에 따라 배포합니다.
라이선스 전문은 `LICENSE-APACHE`에서 확인할 수 있습니다.

## Lucide Icons

`gpui-kit-assets`에 포함된 [Lucide Icons](https://lucide.dev)에 다음 고지를 적용합니다.

```text
ISC License

Copyright (c) 2026 Lucide Icons and Contributors

Permission to use, copy, modify, and/or distribute this software for any
purpose with or without fee is hereby granted, provided that the above
copyright notice and this permission notice appear in all copies.

THE SOFTWARE IS PROVIDED "AS IS" AND THE AUTHOR DISCLAIMS ALL WARRANTIES
WITH REGARD TO THIS SOFTWARE INCLUDING ALL IMPLIED WARRANTIES OF
MERCHANTABILITY AND FITNESS. IN NO EVENT SHALL THE AUTHOR BE LIABLE FOR
ANY SPECIAL, DIRECT, INDIRECT, OR CONSEQUENTIAL DAMAGES OR ANY DAMAGES
WHATSOEVER RESULTING FROM LOSS OF USE, DATA OR PROFITS, WHETHER IN AN
ACTION OF CONTRACT, NEGLIGENCE OR OTHER TORTIOUS ACTION, ARISING OUT OF
OR IN CONNECTION WITH THE USE OR PERFORMANCE OF THIS SOFTWARE.
```

### Feather에서 유래한 아이콘

Sticky Memo에서 사용하는 `check`, `plus`, `search`, `trash`, `x` 등 Feather에서 유래한 아이콘에는 다음 고지를 적용합니다.

```text
The MIT License (MIT)

Copyright (c) 2013-present Cole Bemis

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```

## SQLite

`rusqlite`의 `bundled` 피처로 SQLite를 실행 파일에 정적으로 내장합니다.
SQLite는 [공식 저작권 안내](https://www.sqlite.org/copyright.html)에 따라 퍼블릭 도메인(Public Domain)에 속합니다.

## Rust 의존성과 라이선스 정책

저장소의 [Cargo.lock](Cargo.lock)에서 전체 Rust 크레이트 의존성과 버전을 관리합니다.
[deny.toml](deny.toml)에서 허용할 라이선스를 지정하고 `cargo-deny`로 검사합니다.
