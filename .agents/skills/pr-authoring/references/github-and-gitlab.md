# GitHub·GitLab CLI 참고

`repo`는 대상 프로젝트, `remote`는 소스를 푸시한 원격, `head`·`base`는 소스·대상 브랜치명, `number`는 대상 PR 번호 또는 MR IID, `title`은 완성한 제목입니다.

- 같은 프로젝트 기준 예시입니다. 포크는 목록에서 소스 저장소도 대조하고 생성 시 소스 프로젝트를 별도로 지정합니다.
- `git status -sb`로 현재 브랜치와 추적 상태를 확인합니다. 생성 전 `git rev-parse HEAD`가 원격 소스 SHA와 일치해야 합니다.
- 생성·갱신 직전 `git ls-remote --exit-code "$remote" "refs/heads/$head"`의 SHA를 본문 근거와 대조합니다.
- 본문 자리표시자는 완성한 Markdown으로 교체합니다. 단일 인용 heredoc `<<'EOF'`로 백틱과 `$`의 셸 확장을 막습니다.

## GitHub

[열린 PR 목록](https://cli.github.com/manual/gh_pr_list)은 기본 30건입니다. 한도에 닿으면 `--limit`을 늘립니다. SHA를 확인하고 포크는 `headRepositoryOwner`·`headRepository`로 소스 저장소도 대조합니다. [PR 조회](https://cli.github.com/manual/gh_pr_view)로 [갱신](https://cli.github.com/manual/gh_pr_edit) 전 `body` 원문·브랜치 방향과 쓰기 후 저장 결과·`headRefOid`를 대조합니다.

```sh
gh pr list --head "$head" --base "$base" --repo "$repo" --state open --json number,url,headRepositoryOwner,headRepository,headRefOid
gh pr view "$number" --repo "$repo" --json number,title,body,headRefName,headRefOid,isDraft,baseRefName,url,state,mergeable,statusCheckRollup
```

[생성](https://cli.github.com/manual/gh_pr_create) 시 `--head`를 명시해 자동 푸시를 막습니다. Draft에는 `--draft`를 추가합니다.
개인 사용자 포크는 `--head "<owner>:<branch>"`로 지정합니다. 조직 포크는 이 형식을 지원하지 않으므로 `gh pr create --help`와 원격 저장소 구성을 확인합니다.

```sh
gh pr create --repo "$repo" --base "$base" --head "$head" --title "$title" --body-file - <<'EOF'
<완성된 PR 본문 전체>
EOF
```

```sh
gh pr edit "$number" --repo "$repo" --title "$title" --body-file - <<'EOF'
<기존 자료를 보존한 PR 본문 전체>
EOF
```

[체크 조회](https://cli.github.com/manual/gh_pr_checks)에는 `gh pr checks "$number" --repo "$repo"`를 쓰고 완료까지 기다릴 때만 `--watch`를 붙입니다. 생성 직후 비어 있으면 잠시 뒤 재조회하고 계속 비면 “체크 미등록”으로 보고합니다.

## GitLab

- `glab mr`·`glab ci`는 `--repo`로 대상 프로젝트를 명시합니다. 자체 호스팅은 전체 프로젝트 URL도 지원합니다.
- [glab api](https://docs.gitlab.com/cli/api/)의 `--hostname`만으로는 현재 저장소의 `:id`가 바뀌지 않습니다. `--repo` 미지원 시 확인한 숫자 프로젝트 ID를 요청 경로에 직접 씁니다.
- 기본 목록은 열린 MR입니다. [MR 조회](https://docs.gitlab.com/cli/mr/view/)로 [갱신](https://docs.gitlab.com/cli/mr/update/) 전 `description` 원문·`source_branch`·`target_branch`와 쓰기 후 `title`·`description`·`web_url`·`draft`·소스 `sha`를 대조합니다.

```sh
glab mr list --repo "$repo" --source-branch "$head" --target-branch "$base" --output json
glab mr view "$number" --repo "$repo" --output json
```

[생성](https://docs.gitlab.com/cli/mr/create/) 시 `--fill`은 자동 푸시할 수 있어 이미 푸시한 브랜치에 `--push=false`를 명시합니다. `--yes`는 제출 확인을 생략합니다. Draft에는 `--draft`를 추가합니다. `--description -`는 편집기를 열므로 표준 입력에는 `--description-file -`를 씁니다.

```sh
glab mr create --repo "$repo" --target-branch "$base" --source-branch "$head" --title "$title" --description-file - --push=false --yes <<'EOF'
<완성된 MR 본문 전체>
EOF
```

```sh
glab mr update "$number" --repo "$repo" --title "$title" --description-file - <<'EOF'
<기존 자료를 보존한 MR 본문 전체>
EOF
```

무인 환경에서는 대화형 `glab ci view`를 피하고 [CI 조회](https://docs.gitlab.com/cli/ci/get/)에 MR IID를 지정합니다. `glab ci get --merge-request="$number" --repo "$repo" --output json`
