# 아키텍처 결정 기록(ADR)

## 작성 여부

저장소의 ADR 경로·번호 체계·템플릿·색인을 따릅니다. 관례가 없으면 `docs/decisions/0001-include-schema-version-in-order-events.md`처럼 번호를 붙입니다.

- **작성** — 되돌리기 비용이 크거나 여러 서비스·패키지에 영향을 주는 결정, 보안 경계·데이터 형식·API 계약 변경을 기록합니다.
- **갱신** — ADR 하나에 독립적으로 승인·대체할 결정 한 건만 담습니다. 같은 제안은 기존 초안에 반영합니다.
- **생략** — 국소 리팩터링·스타일 변경·단순 수정·미채택 실험은 PR이나 커밋에 기록합니다.

## MADR 템플릿

[MADR 4.0.0 템플릿](https://github.com/adr/madr/blob/4.0.0/template/adr-template.md)의 선택적 YAML frontmatter에는 `status`, `date`, `decision-makers`, `consulted`, `informed`를 씁니다.
`status` 값은 `proposed`, `rejected`, `accepted`, `deprecated`, `superseded by ADR-0123`처럼 소문자로 쓰고 대체 시 후속 ADR 번호를 붙입니다.

## 저장소의 상태·대체 이력 관리

- 승인·기각 근거가 없으면 `proposed`로 둡니다. 결정자와 승인일은 추측하지 않고 기각 시 근거를 기록합니다.
- 승인된 본문은 보존합니다. 후속 결정 없이 적용을 중단하면 상태(`deprecated`)·중단일·근거는 frontmatter 또는 상태 이력 절에만 기록합니다.
- 결정을 바꾸려면 새 ADR을 제안합니다. 승인 후에만 기존 ADR의 상태·날짜·링크를 갱신하고 두 ADR을 번호와 링크로 서로 연결합니다.
- 색인과 양방향 링크를 확인하고 최신 결정까지 이력의 순환·단절을 점검합니다.
