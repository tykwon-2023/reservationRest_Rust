# reservationRest_Rust

Rust(Yew + WebAssembly)로 만든 식당 예약 웹페이지입니다. 기존 Vue 앱 [reservationRest](https://github.com/tykwon-2023/reservationRest) 와 기능, 화면, 데이터베이스가 똑같습니다.

## 준비
- Rust (stable) + WebAssembly 타깃: `rustup target add wasm32-unknown-unknown`
- [Trunk](https://trunkrs.dev/): `cargo install trunk` (또는 GitHub Releases 의 미리 빌드된 파일)

## 실행
```
trunk serve
```
브라우저에서 http://localhost:8080 이 열립니다.

## 빌드
```
trunk build --release                                   # 로컬용 (기준 경로 /)
trunk build --release --public-url /reservationRest_Rust/   # GitHub Pages 용
```
결과물은 `dist/` 에 생성됩니다.

## 기능
- 소개 페이지: 대표 메뉴와 영업 안내
- 예약하기: 날짜(기본값: 한국 시간 오늘, 최대 60일 후), 인원(1~8명), 시간대 선택(시간대별 5테이블, 잔여석/마감/지남 표시), 이름, 휴대폰, 요청사항
- 예약 확인: 휴대폰 번호로 예약 조회 및 취소
- 관리자(`/admin`): 이메일/비밀번호 로그인(새로고침해도 로그인 유지) 후 전체 예약을 날짜·상태별로 보고 취소/방문 완료 처리. 기본 날짜는 한국 시간 오늘, "오늘" 버튼, 날짜 변경 시 목록 즉시 비움, 늦게 도착한 이전 조회 결과 무시, 15초 응답 지연 시 오류 표시

## 기술
- UI: Yew 0.23 + yew-router 0.20 (BrowserRouter, `<base>` 태그의 경로를 basename 으로 사용)
- Firebase 는 JavaScript SDK 없이 REST API 로 직접 호출합니다.
  - Firestore REST: 문서 조회, `:runQuery`(시간대별 잠금 수, 관리자 collection group 조회), `:commit`(예약 생성 = 잠금 + 예약 원자적 배치, 취소, 상태 변경)
  - Firebase Auth REST: `accounts:signInWithPassword`, `securetoken.googleapis.com/v1/token`(토큰 갱신/세션 복원)
- 날짜/시간은 항상 한국 시간(Asia/Seoul, UTC+9) 기준입니다 (`src/seoul_date.rs`).

## 배포
`main` 브랜치에 push 하면 GitHub Actions 가 Rust 로 빌드해서 GitHub Pages 로 자동 배포합니다.
사이트: https://tykwon-2023.github.io/reservationRest_Rust/
관리자: https://tykwon-2023.github.io/reservationRest_Rust/admin

## Firebase
- 프로젝트: `reservationrest-55074` (Spark 무료 요금제) — Vue 앱 reservationRest 와 **같은 데이터베이스**를 사용하므로 두 사이트에서 만든 예약이 서로 보입니다.
- 웹 설정 값은 `src/firebase.rs` 에 있고, 공개되어도 안전한 값입니다. 실제 보안은 `firestore.rules` 가 담당합니다.
- `firestore.rules`, `firestore.indexes.json` 은 Vue 앱과 같은 파일을 참고용으로 함께 두었습니다. 규칙 변경은 한 곳에서만 배포하면 됩니다.

### 데이터 구조
- `phones/{휴대폰 숫자}/reservations/{id}`: 예약 본문 (date, time, people, name, phone, phoneKey, request, status, lockId, createdAt)
- `slots/{날짜_시간_테이블번호}`: 테이블 잠금 문서 (date, time, n). 번호 0~4 → 시간당 5테이블.
