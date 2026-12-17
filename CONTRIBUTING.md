# Sticky Memo 기여 가이드

## 개발 환경 설정

mise를 설치한 뒤 저장소 루트에서 [mise.toml](mise.toml)을 검토하고 다음 명령으로 개발 도구와 Git 훅을 설치합니다.

```sh
mise trust && mise install && lefthook install
```

## 변경과 검증

최신 `main`에서 작업 브랜치를 만들고 변경 범위를 한 가지 주제로 제한합니다.
[작업 지침](AGENTS.md), [코딩 컨벤션](docs/conventions.md), [디자인 시스템](docs/design.md), [아키텍처](docs/architecture.md)를 확인합니다.

저장소 루트에서 자동 수정을 실행하고 변경 내역을 검토한 뒤 전체 검사를 실행합니다.
`mise run fix`는 `--allow-dirty --allow-staged` 옵션으로 워크스페이스 전체를 자동 수정하므로 관련 없는 사용자 변경이 섞여 있으면 실행하지 않고 이번 작업 파일만 정리합니다.

```sh
mise run fix
mise run check
```

검사가 실패하면 원인을 수정하고 다시 실행합니다.

## 커밋과 풀 리퀘스트

1. `docs: 기여 절차 안내`처럼 Conventional Commits 형식으로 커밋합니다. Git 훅은 우회하지 않습니다.
2. 작업 브랜치를 푸시하고 `main`을 대상으로 풀 리퀘스트(PR)를 엽니다. `main`에 직접 푸시하지 않습니다.
3. [PR 템플릿](.github/pull_request_template.md)에 따라 변경 내용과 검증 결과를 작성합니다.

## 라이선스

기여를 제출하면 해당 기여물을 저장소와 동일한 듀얼 라이선스(`MIT OR Apache-2.0`)로 배포하는 데 동의합니다.
