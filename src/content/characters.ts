// B60. Only insert literal Unicode. A site needs no font service, shortcode or plugin.
type Entry = [string, string, string, string?];
function group(category: string, entries: Entry[]) {
  return entries.map(([value, code, name, tags = ""]) => ({
    value, code, name, category, keywords: [value, name, code, category, tags].join(" ").toLowerCase(),
  }));
}

export const characters = [
  ...group("강조", [
    ["✅", "white_check_mark", "완료", "체크 성공 check done ok success"],
    ["❌", "x", "실패", "엑스 오류 취소 cross error fail"],
    ["⚠️", "warning", "주의", "경고 alert caution"],
    ["💡", "bulb", "아이디어", "전구 팁 light idea tip"],
    ["📌", "pushpin", "고정", "핀 메모 중요 pin note"],
    ["🔥", "fire", "불꽃", "불 인기 hot flame"],
    ["⭐", "star", "별", "즐겨찾기 favorite"],
    ["✨", "sparkles", "반짝임", "반짝 새 기능 new"],
    ["❗", "exclamation", "느낌표", "중요 주의 important"],
    ["❓", "question", "물음표", "질문 help"],
    ["ℹ️", "information_source", "정보", "안내 info"],
    ["🎯", "dart", "목표", "과녁 target goal"],
    ["🔍", "mag", "돋보기", "검색 찾기 search find"],
    ["💬", "speech_balloon", "말풍선", "댓글 comment chat"],
    ["📝", "memo", "메모", "문서 기록 글 note write"],
    ["📢", "loudspeaker", "공지", "확성기 announcement"],
  ]),
  ...group("개발", [
    ["🚀", "rocket", "로켓", "발사 배포 출시 launch ship deploy"],
    ["💻", "computer", "노트북", "컴퓨터 laptop pc code"],
    ["🐛", "bug", "버그", "벌레 오류 debug issue"],
    ["🛠️", "hammer_and_wrench", "개발 도구", "공구 tools fix build"],
    ["📦", "package", "패키지", "상자 박스 box module"],
    ["🔒", "lock", "잠금", "자물쇠 보안 security locked"],
    ["🔓", "unlock", "잠금 해제", "자물쇠 open"],
    ["🔑", "key", "열쇠", "키 인증 auth"],
    ["⚙️", "gear", "설정", "톱니바퀴 settings config"],
    ["🔧", "wrench", "렌치", "수정 fix tool"],
    ["⚡", "zap", "번개", "속도 성능 lightning performance fast"],
    ["🧪", "test_tube", "테스트", "시험관 실험 test experiment"],
    ["🧩", "jigsaw", "퍼즐", "구성요소 plugin puzzle"],
    ["🔗", "link", "링크", "연결 주소 url chain"],
    ["🌐", "globe_with_meridians", "웹", "세계 인터넷 지구 network web"],
    ["☁️", "cloud", "클라우드", "구름 서버 server"],
    ["📁", "file_folder", "폴더", "디렉터리 directory"],
    ["📄", "page_facing_up", "파일", "페이지 문서 file document"],
    ["💾", "floppy_disk", "저장", "디스크 save"],
    ["📊", "bar_chart", "차트", "통계 그래프 graph stats"],
    ["🗃️", "card_file_box", "데이터베이스", "저장소 db database"],
    ["🐳", "whale", "고래", "도커 docker"],
    ["🦀", "crab", "게", "러스트 rust"],
    ["🐍", "snake", "뱀", "파이썬 python"],
  ]),
  ...group("표정", [
    ["😀", "grinning", "활짝 웃음", "happy smile"],
    ["😊", "blush", "미소", "웃음 smile"],
    ["😂", "joy", "웃는 눈물", "laugh tears"],
    ["🤔", "thinking", "고민", "생각 question"],
    ["😅", "sweat_smile", "머쓱", "땀"],
    ["😢", "cry", "눈물", "슬픔 sad"],
    ["👍", "thumbsup", "좋아요", "추천 엄지 like good +1"],
    ["👀", "eyes", "눈", "보기 look"],
    ["👏", "clap", "박수", "축하"],
    ["🎉", "tada", "축하", "파티 party celebration"],
    ["❤️", "heart", "하트", "사랑 love"],
    ["🙏", "pray", "감사", "부탁 thanks"],
  ]),
  ...group("화살표", [
    ["→", "arrow_right", "오른쪽", "우측 다음 right next"],
    ["←", "arrow_left", "왼쪽", "좌측 이전 left previous"],
    ["↑", "arrow_up", "위쪽", "상단 up"],
    ["↓", "arrow_down", "아래쪽", "하단 down"],
    ["↔", "left_right_arrow", "좌우 양방향", "both"],
    ["↕", "arrow_up_down", "상하 양방향"],
    ["⇒", "implies", "오른쪽 이중", "double arrow right"],
    ["⇐", "implied_by", "왼쪽 이중", "double arrow left"],
    ["⇔", "iff", "양방향 이중", "double arrow both 동치"],
    ["↗", "arrow_upper_right", "오른쪽 위", "새 창 external"],
    ["↘", "arrow_lower_right", "오른쪽 아래"],
    ["↙", "arrow_lower_left", "왼쪽 아래"],
    ["↖", "arrow_upper_left", "왼쪽 위"],
    ["↳", "return_right", "들여쓰기", "줄바꿈 indent"],
    ["↵", "return", "줄바꿈", "엔터 enter"],
    ["⟳", "refresh", "새로고침", "다시 reload"],
  ]),
  ...group("수학", [
    ["≠", "neq", "같지 않음", "부등호 not equal"],
    ["≤", "leq", "이하", "부등호 less equal"],
    ["≥", "geq", "이상", "부등호 greater equal"],
    ["≈", "approx", "근사", "비슷함 about"],
    ["±", "plus_minus", "플러스 마이너스", "더하기 빼기"],
    ["×", "times", "곱하기", "곱셈 multiply"],
    ["÷", "divide", "나누기", "나눗셈 division"],
    ["−", "minus", "빼기", "음수"],
    ["∞", "infinity", "무한대"],
    ["√", "sqrt", "제곱근", "루트 root"],
    ["∑", "sum", "합계", "시그마 sigma"],
    ["∏", "product", "곱", "파이"],
    ["∫", "integral", "적분"],
    ["π", "pi", "원주율", "파이"],
    ["Δ", "delta", "델타", "변화량"],
    ["λ", "lambda", "람다"],
    ["∈", "element", "원소", "집합 set"],
    ["∅", "empty_set", "공집합"],
    ["∩", "intersection", "교집합"],
    ["∪", "union", "합집합"],
    ["²", "squared", "제곱", "위 첨자"],
    ["³", "cubed", "세제곱", "위 첨자"],
    ["°", "degree", "도", "각도 온도"],
    ["∴", "therefore", "따라서", "결론"],
  ]),
  ...group("트리", [
    ["├─", "tree_branch", "중간 가지", "폴더 디렉터리 folder directory"],
    ["└─", "tree_last", "마지막 가지", "폴더 디렉터리 folder directory"],
    ["│", "tree_vertical", "세로선", "수직 폴더"],
    ["─", "tree_horizontal", "가로선", "수평 폴더"],
    ["┌", "tree_top_left", "왼쪽 위 모서리"],
    ["┐", "tree_top_right", "오른쪽 위 모서리"],
    ["└", "tree_bottom_left", "왼쪽 아래 모서리"],
    ["┘", "tree_bottom_right", "오른쪽 아래 모서리"],
    ["├", "tree_left", "왼쪽 분기"],
    ["┤", "tree_right", "오른쪽 분기"],
    ["┬", "tree_top", "위쪽 분기"],
    ["┴", "tree_bottom", "아래쪽 분기"],
    ["┼", "tree_cross", "교차선", "십자"],
  ]),
  ...group("기호", [
    ["✓", "check", "체크", "확인 완료"],
    ["☐", "box", "빈 체크 상자", "checkbox"],
    ["☑", "checked", "체크 상자", "checkbox"],
    ["※", "reference", "참고", "주석 note"],
    ["·", "middle_dot", "가운뎃점", "가운데 점 구분"],
    ["•", "bullet", "글머리표", "점 목록"],
    ["…", "ellipsis", "말줄임표", "생략 점"],
    ["—", "em_dash", "긴 줄표", "대시"],
    ["–", "en_dash", "짧은 줄표", "대시"],
    ["○", "circle", "빈 원", "동그라미"],
    ["●", "black_circle", "원", "동그라미"],
    ["■", "square", "사각형", "네모"],
    ["▶", "play", "재생", "세모 삼각형"],
    ["★", "black_star", "검은 별"],
    ["©", "copyright", "저작권"],
    ["®", "registered", "등록 상표"],
    ["™", "tm", "상표", "trademark"],
    ["⌘", "command", "커맨드", "맥 mac cmd"],
    ["⌥", "option", "옵션", "맥 mac alt"],
    ["⇧", "shift", "시프트", "키보드 keyboard"],
    ["⌃", "control", "컨트롤", "키보드 ctrl"],
  ]),
];
export type CharacterItem = typeof characters[number];
export const categories = [...new Set(characters.map(item => item.category))];
const byCode = new Map(characters.map(item => [item.code, item]));

export function searchCharacters(raw: string, source = characters) {
  const query = raw.trim().toLowerCase().replace(/^:|:$/g, "");
  if (!query) return source;
  const parts = query.split(/\s+/);
  const score = (item: CharacterItem) =>
    [item.code, item.name, item.value].includes(query) ? 0 :
      item.code.startsWith(query) || item.name.startsWith(query) ? 1 : 2;
  return source.filter(item => parts.every(term => item.keywords.includes(term)))
    .sort((a, b) => score(a) - score(b));
}

type Saved = { recent: string[]; favorites: string[] };
const key = "inn.characters.v1";

function readSaved(): Saved {
  const clean = (list: unknown) => Array.isArray(list) ? [...new Set(list.filter(code => byCode.has(code)))] : [];
  try {
    const data = JSON.parse(localStorage.getItem(key) || "{}");
    return { recent: clean(data.recent).slice(0, 24), favorites: clean(data.favorites) };
  } catch {
    return { recent: [], favorites: [] };
  }
}

let saved = readSaved();
export function characterHistory() { return saved; }

function save(next: Saved) {
  saved = next;
  try { localStorage.setItem(key, JSON.stringify(next)); } catch { /* Session-only when storage is unavailable. */ }
  return next;
}

export function rememberCharacter({ code }: CharacterItem) {
  return save({ ...saved, recent: [code, ...saved.recent.filter(c => c !== code)].slice(0, 24) });
}

export function toggleFavorite({ code }: CharacterItem) {
  const list = saved.favorites;
  return save({ ...saved, favorites: list.includes(code) ? list.filter(c => c !== code) : [code, ...list] });
}

// B66. Choose a non-empty list on open, while still allowing an explicit visit to an empty tab.
export function initialCharacterCategory({ favorites, recent }: Saved) {
  return favorites.length ? "즐겨찾기" : recent.length ? "최근" : "전체";
}

export function characterList(category: string, query: string, history: Saved) {
  if (category === "최근" || category === "즐겨찾기") {
    const codes = category === "최근" ? history.recent : history.favorites;
    return searchCharacters(query, codes.map(code => byCode.get(code)!));
  }
  return searchCharacters(query, category === "전체" ? characters : characters.filter(item => item.category === category));
}
