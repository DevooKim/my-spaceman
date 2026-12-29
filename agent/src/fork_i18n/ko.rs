//! My Spaceman: English-to-Korean translation table and dynamic pattern matchers for the
//! Settings window.

use std::{borrow::Cow, collections::HashMap, sync::OnceLock};

/// Exact English-to-Korean pairs for static Settings strings.
///
/// Do not translate: config keys/values, command names, key glyphs/chords, bundle IDs,
/// product/app names (`My Spaceman`, `Spaceman`), or file paths.
pub(crate) const TABLE: &[(&str, &str)] = &[
    // Sidebar panes & navigation
    ("General", "일반"),
    ("Layout", "레이아웃"),
    ("Rules", "규칙"),
    ("Workspaces", "워크스페이스"),
    ("Shortcuts", "단축키"),
    ("Activity", "활동"),
    ("Labs", "실험실"),
    // Updates (sidebar foot & General › Updates)
    ("Updates", "업데이트"),
    ("Update channel", "업데이트 채널"),
    ("Stable", "안정"),
    ("Dev", "개발"),
    ("Tested releases", "검증된 릴리스"),
    ("Every change merged to dev", "dev에 병합된 모든 변경 사항"),
    ("Check for updates", "업데이트 확인"),
    ("Checking for updates…", "업데이트 확인 중…"),
    ("Spaceman is up to date", "최신 버전입니다"),
    ("Downloading update…", "업데이트 다운로드 중…"),
    ("Channel switch ready", "채널 전환 준비됨"),
    ("Update available", "업데이트 가능"),
    ("Restarting…", "재시작 중…"),
    ("Quit and reopen Spaceman", "Spaceman 종료 후 다시 열기"),
    ("Update install failed", "업데이트 설치 실패"),
    ("Update check failed", "업데이트 확인 실패"),
    ("Built from source", "소스에서 빌드됨"),
    ("Updates unavailable", "업데이트 사용 불가"),
    ("Install & restart", "설치 후 재시작"),
    ("Download update", "업데이트 다운로드"),
    ("Review switch", "전환 확인"),
    ("Download", "다운로드"),
    ("Check again", "다시 확인"),
    (
        "Windows are restored before it restarts",
        "재시작하기 전에 모든 창을 복원합니다",
    ),
    ("Switching installs it", "전환하면 해당 버전을 설치합니다"),
    (
        "This copy can't replace itself. Download it, or move Spaceman to Applications to update in place.",
        "이 복사본은 자체 교체할 수 없습니다. 다운로드하거나 Spaceman을 응용 프로그램 폴더로 옮기면 바로 업데이트할 수 있습니다.",
    ),
    (
        "Quit and reopen Spaceman to finish updating",
        "업데이트를 마치려면 Spaceman을 종료한 뒤 다시 여세요",
    ),
    (
        "The update didn't install",
        "업데이트를 설치하지 못했습니다",
    ),
    (
        "Couldn't check for updates",
        "업데이트를 확인할 수 없습니다",
    ),
    ("It tries again soon", "잠시 후 다시 시도합니다"),
    // General pane
    ("Accessibility", "손쉬운 사용"),
    ("Device Control and Data Access", "기기 제어 및 데이터 접근"),
    (
        "System & App Protection Override",
        "시스템 및 앱 보호 재정의",
    ),
    (
        "Required to move and resize windows",
        "창을 이동하고 크기를 조절하려면 필요합니다",
    ),
    ("Open System Settings", "시스템 설정 열기"),
    ("Automatic tiling", "자동 타일링"),
    (
        "Windows stay where you place them",
        "창이 배치한 위치에 그대로 유지됩니다",
    ),
    ("Launch at login", "로그인 시 실행"),
    (
        "Waiting for approval in System Settings › Login Items",
        "시스템 설정 › 로그인 항목에서 승인 대기 중입니다",
    ),
    ("Pause on built-in display", "내장 디스플레이에서 일시 중지"),
    (
        "Resumes automatically when an external display connects",
        "외장 디스플레이를 연결하면 자동으로 재개합니다",
    ),
    ("Interface", "인터페이스"),
    ("Workspace HUD", "워크스페이스 HUD"),
    ("Off", "끔"),
    ("Icons", "아이콘"),
    ("Layouts", "레이아웃"),
    ("Each workspace's apps", "각 워크스페이스의 앱을 표시합니다"),
    (
        "Each workspace's layout",
        "각 워크스페이스의 레이아웃을 표시합니다",
    ),
    ("Customize…", "사용자화…"),
    ("Menu bar icon", "메뉴 막대 아이콘"),
    ("Full", "전체"),
    ("Compact", "간략히"),
    (
        "A layout and number for each display",
        "디스플레이마다 레이아웃과 번호를 표시합니다",
    ),
    (
        "One layout and number: the focused display's",
        "포커스된 디스플레이의 레이아웃과 번호만 표시합니다",
    ),
    (
        "Hidden; open Spaceman again to get here",
        "숨김 상태입니다. 설정을 열려면 Spaceman을 다시 실행하세요",
    ),
    ("Mouse follows focus", "포커스에 따라 마우스 이동"),
    ("Display", "디스플레이"),
    ("Window", "창"),
    (
        "Jumps to the focused display",
        "포커스된 디스플레이로 포인터를 이동합니다",
    ),
    (
        "Jumps to the focused window",
        "포커스된 창으로 포인터를 이동합니다",
    ),
    // My Spaceman: Language row
    ("Language", "언어"),
    ("System", "시스템"),
    // General › Configuration & Leave
    ("Configuration", "구성"),
    ("Show in Finder", "Finder에서 보기"),
    ("Setup tour", "설정 가이드"),
    ("Run", "실행"),
    ("Quit Spaceman", "Spaceman 종료"),
    (
        "Puts every window back first",
        "먼저 모든 창을 원래 위치로 복원합니다",
    ),
    ("Pause & restore windows", "일시 중지 및 창 복원"),
    ("Quit", "종료"),
    // General › HUD Customize sheet
    ("Position", "위치"),
    ("Bottom", "하단"),
    ("Top", "상단"),
    ("Workspaces on each display", "디스플레이별 워크스페이스"),
    (
        "Each display's capsule lists the workspaces assigned to it",
        "각 디스플레이의 캡슐에 할당된 워크스페이스를 표시합니다",
    ),
    ("Done", "완료"),
    // Release notes sheet (MY-142)
    ("Release notes", "릴리즈 노트"),
    ("Installed", "설치됨"),
    // Layout pane
    ("Layout preview", "레이아웃 미리보기"),
    ("Three windows", "창 3개"),
    (
        "One window on an ultrawide display",
        "울트라와이드 디스플레이의 단일 창",
    ),
    ("New windows", "새 창"),
    ("Dwindle", "분할"),
    ("Columns", "열"),
    ("Scroll", "스크롤"),
    (
        "Splits the longer side of each tile",
        "각 타일의 긴 변을 분할합니다",
    ),
    ("Places windows side by side", "창을 나란히 배치합니다"),
    (
        "Scrolls a strip of columns to the focused one",
        "열 스트립을 포커스된 열로 스크롤합니다",
    ),
    ("Columns in view", "표시할 열 수"),
    (
        "More columns wait behind the focused window",
        "초과하는 열은 포커스된 창 뒤에 대기합니다",
    ),
    ("Column width", "열 너비"),
    ("Center focused column", "포커스된 열 가운데 정렬"),
    ("Animate scrolling", "스크롤 애니메이션"),
    (
        "Windows slide to their new places on the strip",
        "창이 스트립의 새 자리로 미끄러지듯 이동합니다",
    ),
    ("Never", "안 함"),
    ("Always", "항상"),
    ("On overflow", "넘칠 때"),
    (
        "Otherwise scrolls the least that shows it whole",
        "그 외에는 열 전체가 보일 만큼만 스크롤합니다",
    ),
    (
        "Where a new column starts; shortcuts change the focused one",
        "새 열의 기본 너비이며, 단축키로 포커스된 열의 너비를 바꿉니다",
    ),
    ("Gaps", "간격"),
    ("Window gaps", "창 간격"),
    ("Between windows", "창 사이"),
    (
        "Dragging evens out every gap",
        "드래그하면 모든 간격을 동일하게 맞춥니다",
    ),
    ("Customize separately", "개별 설정"),
    ("Screen edges", "화면 가장자리"),
    (
        "Each edge is set on its own",
        "각 가장자리가 개별적으로 설정되어 있습니다",
    ),
    ("Top edge", "상단 가장자리"),
    ("Bottom edge", "하단 가장자리"),
    ("Left edge", "왼쪽 가장자리"),
    ("Right edge", "오른쪽 가장자리"),
    ("Wide displays", "와이드 디스플레이"),
    (
        "Lone window and Fullscreen Layout",
        "단독 창 및 전체 화면 레이아웃",
    ),
    ("Single-window width", "단일 창 너비"),
    ("Single-window height", "단일 창 높이"),
    // Layout › Floating windows (My Spaceman)
    ("Floating windows", "플로팅 창"),
    (
        "Option-Shift-Space and new floats",
        "Option-Shift-Space 및 새 플로팅 창",
    ),
    ("First float size", "첫 플로팅 크기"),
    ("Small", "작게"),
    ("Medium", "보통"),
    ("Large", "크게"),
    ("Largest first float", "첫 플로팅 최대 크기"),
    ("Stay within the tile", "타일 크기 이내로 제한"),
    (
        "No larger than the tile it leaves",
        "원래 타일보다 커지지 않도록 제한합니다",
    ),
    ("App sizes", "앱별 크기"),
    (
        "An app's own first-float size",
        "앱별 첫 플로팅 크기를 지정합니다",
    ),
    ("Add app", "앱 추가"),
    ("Custom", "사용자 지정"),
    ("Remove", "제거"),
    ("No other apps are running", "실행 중인 다른 앱이 없습니다"),
    // Layout › Per workspace (My Spaceman)
    ("Per workspace", "워크스페이스별 설정"),
    (
        "Overrides the settings above",
        "위 전역 설정보다 우선 적용됩니다",
    ),
    ("Workspace settings", "워크스페이스 설정"),
    (
        "A workspace's own layout and lone-window size",
        "워크스페이스별 레이아웃과 단일 창 크기를 지정합니다",
    ),
    ("Add workspace", "워크스페이스 추가"),
    ("Default", "기본값"),
    ("Tile only chosen apps", "선택한 앱만 타일링"),
    (
        "Every other app's new windows open floating here",
        "그 외 앱의 새 창은 이 워크스페이스에서 플로팅으로 열립니다",
    ),
    ("Tiled apps", "타일링할 앱"),
    ("No app tiles here yet", "아직 타일링할 앱이 없습니다"),
    // Rules pane (map)
    ("Where new windows open", "새 창이 열릴 위치"),
    (
        "Optional. Any window can move to any workspace",
        "선택 사항입니다. 모든 창은 언제든 다른 워크스페이스로 옮길 수 있습니다",
    ),
    ("Floating", "플로팅"),
    ("Floating by default", "기본 플로팅 앱"),
    ("Add an app here", "여기에 앱 추가"),
    ("Running apps", "실행 중인 앱"),
    ("No apps are running", "실행 중인 앱이 없습니다"),
    ("Title filter…", "제목 필터…"),
    ("Pin on all workspaces", "모든 워크스페이스에 고정"),
    ("Float", "플로팅"),
    ("Tile", "타일"),
    ("Remove rule", "규칙 제거"),
    ("Any app", "모든 앱"),
    // Rules › Filter sheet
    ("Title", "제목"),
    ("Match", "비교 방식"),
    ("Contains", "포함"),
    ("Exact", "일치"),
    ("Open windows", "열린 창"),
    ("Reading…", "읽는 중…"),
    ("None to show", "표시할 창 없음"),
    ("Any title", "모든 제목"),
    (
        "Every window already has a rule",
        "이미 모든 창에 대한 규칙이 있습니다",
    ),
    (
        "These windows already have a rule",
        "이 창들에 대한 규칙이 이미 있습니다",
    ),
    ("Every window", "모든 창"),
    ("Only matching windows", "일치하는 창만"),
    ("Cancel", "취소"),
    ("Save", "저장"),
    ("Add", "추가"),
    // Workspaces pane
    ("Multi-display", "다중 디스플레이"),
    (
        "Separate workspaces per display",
        "디스플레이별 독립 워크스페이스",
    ),
    (
        "Each connected display gets its own 1–10",
        "연결된 디스플레이마다 독립된 1–10을 사용합니다",
    ),
    (
        "One shared set of workspaces 1–10 across displays",
        "모든 디스플레이가 워크스페이스 1–10을 공유합니다",
    ),
    ("Connected displays", "연결된 디스플레이"),
    ("Workspaces 1–10", "워크스페이스 1–10"),
    ("Launch when closed", "닫혀 있을 때 실행"),
    ("Named workspaces", "이름 있는 워크스페이스"),
    ("Shared across displays", "디스플레이 간 공유됨"),
    ("Main", "주 디스플레이"),
    ("Secondary", "보조 디스플레이"),
    ("Main display", "주 디스플레이"),
    ("Secondary display", "보조 디스플레이"),
    ("Default for 1–5", "1–5 기본"),
    ("Default for 6–10", "6–10 기본"),
    (
        "Default for 6–10 · main when unplugged",
        "6–10 기본 · 연결 해제 시 주 디스플레이",
    ),
    ("Disconnected displays", "연결 해제된 디스플레이"),
    ("Saved in config.toml", "config.toml에 저장됨"),
    ("Not connected", "연결 안 됨"),
    (
        "Not connected · uses Main until it returns",
        "연결 안 됨 · 다시 연결될 때까지 주 디스플레이 사용",
    ),
    ("No workspaces assigned", "할당된 워크스페이스 없음"),
    ("Launch", "실행"),
    ("Launch app on switch", "전환 시 앱 실행"),
    (
        "Launch an app when switching here if closed",
        "이 워크스페이스로 전환할 때 닫혀 있으면 앱 실행",
    ),
    ("None", "없음"),
    // Shortcuts pane
    ("Modifier", "보조 키"),
    ("Base modifier", "기본 보조 키"),
    ("Switch & move", "전환 및 이동"),
    ("Tiling & windows", "타일링 및 창"),
    (
        "Previous shortcuts still run",
        "이전 단축키가 계속 실행 중입니다",
    ),
    (
        "These rows show config.toml, which wasn't applied",
        "아래 항목은 적용되지 않은 config.toml 내용입니다",
    ),
    ("Built-in shortcuts are off", "기본 단축키가 꺼져 있습니다"),
    (
        "defaults = false in config.toml: only your bindings run",
        "config.toml에서 defaults = false입니다. 직접 지정한 단축키만 작동합니다",
    ),
    ("Built-in shortcuts not running", "기본 단축키 실행 안 됨"),
    ("Custom shortcuts", "사용자 지정 단축키"),
    ("Reset to defaults", "기본값으로 재설정"),
    ("Not running yet", "아직 실행되지 않음"),
    (
        "Still runs previous shortcuts",
        "이전 단축키가 계속 실행 중입니다",
    ),
    ("Paused by Secure Input", "보안 입력으로 일시 중지됨"),
    ("Active during Secure Input", "보안 입력 중에도 활성"),
    ("Press shortcut", "단축키 입력"),
    ("Not set", "설정 안 됨"),
    ("or", "또는"),
    ("Delete to clear", "Delete 키로 지우기"),
    ("Esc to cancel", "Esc 키로 취소"),
    ("Add ⌥, ⌃ or ⌘", "⌥, ⌃ 또는 ⌘ 키를 함께 누르세요"),
    (
        "⇧ alone isn't enough: add ⌥, ⌃ or ⌘",
        "⇧만으로는 부족합니다. ⌥, ⌃ 또는 ⌘를 추가하세요",
    ),
    (
        "That key can't be a shortcut",
        "이 키는 단축키로 사용할 수 없습니다",
    ),
    // Shortcuts › Workspace rows & actions
    ("Switch to a named workspace", "이름 있는 워크스페이스 전환"),
    (
        "Move window to a named workspace",
        "이름 있는 워크스페이스로 창 이동",
    ),
    ("Previous workspace", "이전 워크스페이스"),
    (
        "Move workspace to next display",
        "다음 디스플레이로 워크스페이스 이동",
    ),
    (
        "Step to next workspace on display",
        "디스플레이의 다음 워크스페이스로 이동",
    ),
    (
        "Step to previous workspace on display",
        "디스플레이의 이전 워크스페이스로 이동",
    ),
    (
        "Move window to next workspace on display",
        "디스플레이의 다음 워크스페이스로 창 이동",
    ),
    (
        "Move window to previous workspace on display",
        "디스플레이의 이전 워크스페이스로 창 이동",
    ),
    // Shortcuts › Layout actions
    ("Next window", "다음 창"),
    ("Previous window", "이전 창"),
    ("Last used window", "최근 사용한 창"),
    ("Focus left", "왼쪽 포커스"),
    ("Focus down", "아래 포커스"),
    ("Focus up", "위 포커스"),
    ("Focus right", "오른쪽 포커스"),
    ("Move left", "왼쪽으로 이동"),
    ("Move down", "아래로 이동"),
    ("Move up", "위로 이동"),
    ("Move right", "오른쪽으로 이동"),
    ("Flip split", "분할 방향 전환"),
    ("Shrink tile", "타일 축소"),
    ("Grow tile", "타일 확대"),
    ("Toggle floating window", "플로팅 창 전환"),
    ("Fullscreen layout", "전체 화면 레이아웃"),
    ("Balance layout", "레이아웃 균등화"),
    ("Next column width", "다음 열 너비"),
    ("Previous column width", "이전 열 너비"),
    ("Full-width column", "전체 너비 열"),
    ("Center column", "열 가운데 정렬"),
    ("Focus first column", "첫 열로 포커스"),
    ("Focus last column", "마지막 열로 포커스"),
    ("Move column left", "열을 왼쪽으로 이동"),
    ("Move column right", "열을 오른쪽으로 이동"),
    ("Move column to start", "열을 맨 앞으로 이동"),
    ("Move column to end", "열을 맨 뒤로 이동"),
    ("Consume or expel left", "왼쪽 열에 합치기 또는 빼내기"),
    ("Consume or expel right", "오른쪽 열에 합치기 또는 빼내기"),
    ("Pin column left", "열을 왼쪽에 고정"),
    ("Pin column right", "열을 오른쪽에 고정"),
    ("Retile", "다시 타일링"),
    (
        "Move window to or from the scratchpad",
        "스크래치패드로 창 이동/꺼내기",
    ),
    ("Show or hide the scratchpad", "스크래치패드 표시/숨기기"),
    // Shortcuts › Trackpad swipe
    ("Workspace swipe", "워크스페이스 스와이프"),
    ("3 fingers", "세 손가락"),
    ("4 fingers", "네 손가락"),
    (
        "Swipes stay with macOS",
        "스와이프 제스처를 macOS가 처리합니다",
    ),
    (
        "Swipe left or right to switch workspaces",
        "좌우로 스와이프해 워크스페이스를 전환합니다",
    ),
    (
        "Swipe left or right; 3-finger gestures stay with macOS",
        "좌우로 스와이프해 전환하며, 세 손가락 제스처는 macOS가 유지합니다",
    ),
    ("Swipe distance", "스와이프 거리"),
    ("Short", "짧게"),
    ("Normal", "보통"),
    ("Long", "길게"),
    // Labs pane
    ("Focus", "포커스"),
    ("Focus border", "포커스 테두리"),
    (
        "Highlights the focused window with a subtle ring",
        "포커스된 창을 은은한 테두리로 강조합니다",
    ),
    ("Dim inactive displays", "비활성 디스플레이 어둡게"),
    (
        "Dims displays you aren't typing on",
        "입력 중이 아닌 디스플레이를 어둡게 표시합니다",
    ),
    ("Focus follows mouse", "마우스에 따라 포커스 이동"),
    (
        "Focuses the tile under the pointer without clicking",
        "클릭하지 않아도 포인터 아래의 타일에 포커스합니다",
    ),
    ("Window tools", "창 도구"),
    ("Window overlay", "창 오버레이"),
    ("Scratchpad", "스크래치패드"),
    (
        "Stash a window with ⌥⇧\\ and toggle it with ⌥\\",
        "⌥⇧\\로 창을 보관하고 ⌥\\로 표시하거나 숨깁니다",
    ),
    ("Switching", "전환"),
    ("⌘Tab switcher", "⌘Tab 전환기"),
    (
        "Cycles windows across every workspace, most recent first",
        "모든 워크스페이스의 창을 최근 사용 순으로 전환합니다",
    ),
    ("Interactive swipe picker", "대화형 스와이프 선택기"),
    (
        "Glides across workspaces in the HUD while swiping; switches on lift",
        "스와이프하는 동안 HUD에서 워크스페이스를 미리 보고 손을 떼면 전환합니다",
    ),
    ("Diagnostics", "진단"),
    (
        "Adds the Activity pane to the sidebar for logs and diagnostics",
        "로그 및 진단을 위한 활동 탭을 사이드바에 추가합니다",
    ),
    // Activity pane
    ("Health (last 24 hours)", "상태 (최근 24시간)"),
    ("Runtime", "런타임"),
    ("Automatic tiling active", "자동 타일링 활성"),
    (
        "Paused · Parked windows restored",
        "일시 중지됨 · 보관된 창 복원됨",
    ),
    ("Agent disconnected", "에이전트 연결 끊김"),
    ("Layout issues", "레이아웃 문제"),
    ("Placement recall", "배치 기억"),
    ("Window recovery", "창 복구"),
    ("Recent activity", "최근 활동"),
    (
        "Couldn't read arrangement journal",
        "배치 저널을 읽을 수 없습니다",
    ),
    ("No arrangement events yet", "아직 배치 이벤트가 없습니다"),
    (
        "Starts, restores, recalls, and layout issues show up here",
        "시작, 복원, 배치 기억 및 레이아웃 문제가 여기에 표시됩니다",
    ),
    ("Journal", "저널"),
    ("Snapshot", "스냅샷"),
    (
        "Records the current arrangement for spaceman doctor",
        "spaceman doctor용으로 현재 창 배치를 기록합니다",
    ),
    ("Save snapshot", "스냅샷 저장"),
    ("Agent stopped cleanly", "에이전트가 정상 종료됨"),
    (
        "Parked windows restored before exit.",
        "종료 전 보관된 창을 복원했습니다.",
    ),
    ("Snapshot saved", "스냅샷 저장됨"),
    (
        "Recorded the full arrangement for spaceman doctor.",
        "spaceman doctor용 전체 배치를 기록했습니다.",
    ),
    (
        "Secure Input paused ⌥ shortcuts",
        "보안 입력이 ⌥ 단축키를 일시 중지함",
    ),
    (
        "⌃⌥ and ⌘⌥ shortcuts keep working.",
        "⌃⌥ 및 ⌘⌥ 단축키는 계속 작동합니다.",
    ),
    (
        "macOS turned off the key check",
        "macOS가 키 감지를 비활성화함",
    ),
    (
        "Spaceman was slow to answer and turned it back on.",
        "Spaceman 응답이 지연되어 다시 활성화했습니다.",
    ),
    ("Paused automatic tiling", "자동 타일링 일시 중지됨"),
    (
        "Paused or quitting Spaceman",
        "Spaceman 일시 중지 또는 종료",
    ),
    (
        "Startup recovery without saved workspaces",
        "저장된 워크스페이스 없이 시작 복구됨",
    ),
    ("Resumed saved workspaces", "저장된 워크스페이스 복원됨"),
    ("Fresh workspace state", "새 워크스페이스 상태"),
    // Anomaly labels & meanings
    ("Leaked", "누출됨"),
    ("Stranded", "화면 밖 이탈"),
    ("Parked but visible", "보관 상태이나 표시됨"),
    ("Unadopted", "미관리 창"),
    ("Constrained overlap", "크기 제한 겹침"),
    ("Misplaced", "위치 불일치"),
    ("Missing", "사라짐"),
    ("Parking exempt", "보관 제외됨"),
    (
        "Visible although its workspace is hidden",
        "워크스페이스가 숨겨져 있으나 창이 보입니다",
    ),
    (
        "Off screen although its workspace is visible",
        "워크스페이스가 표시 중이나 창이 화면 밖에 있습니다",
    ),
    (
        "Marked hidden but on screen",
        "숨김으로 표시되어 있으나 화면에 보입니다",
    ),
    (
        "On screen but owned by no workspace",
        "화면에 보이나 어떤 워크스페이스에도 속하지 않습니다",
    ),
    (
        "A tile that resisted resizing overlaps another visible tile on its workspace",
        "크기 조절을 거부한 타일이 같은 워크스페이스의 다른 타일과 겹칩니다",
    ),
    (
        "Not where its layout puts it",
        "레이아웃이 지정한 위치에 있지 않습니다",
    ),
    (
        "Owned but gone from the window server",
        "관리 중이나 윈도우 서버에서 사라졌습니다",
    ),
    (
        "Stopped hiding after repeatedly un-parking itself",
        "반복적으로 보관 해제되어 숨기기를 중단했습니다",
    ),
    // Shared controls (permission_control, etc.)
    ("Allow", "허용"),
    ("Allowed", "허용됨"),
    ("just now", "방금 전"),
];

fn lookup_table() -> &'static HashMap<&'static str, &'static str> {
    static MAP: OnceLock<HashMap<&'static str, &'static str>> = OnceLock::new();
    MAP.get_or_init(|| TABLE.iter().copied().collect())
}

/// Translates `src` to Korean, or returns `None` when no entry or pattern matches.
pub(crate) fn translate(src: &str) -> Option<Cow<'static, str>> {
    if let Some(&hit) = lookup_table().get(src) {
        return Some(Cow::Borrowed(hit));
    }
    translate_dynamic(src).map(Cow::Owned)
}

/// Translates `src` if possible, else returns `src` unchanged.
fn translate_or_keep(src: &str) -> Cow<'_, str> {
    match translate(src) {
        Some(Cow::Borrowed(s)) => Cow::Borrowed(s),
        Some(Cow::Owned(s)) => Cow::Owned(s),
        None => Cow::Borrowed(src),
    }
}

fn translate_dynamic(src: &str) -> Option<String> {
    // Sidebar version stamp
    if let Some(ver) = src.strip_prefix("Version ") {
        return Some(format!("버전 {ver}"));
    }

    // Updates notices & buttons
    if let Some(rest) = src.strip_prefix("Spaceman ") {
        if let Some(ver) = rest.strip_suffix(" is ready") {
            return Some(format!("Spaceman {ver} 설치 준비됨"));
        }
        if let Some(ver) = rest.strip_suffix(" is out") {
            return Some(format!("Spaceman {ver} 출시됨"));
        }
        if let Some(ver) = rest.strip_suffix(" is installed") {
            return Some(format!("Spaceman {ver} 설치 완료"));
        }
        if let Some((ver, channel)) = rest.split_once(" is on ") {
            return Some(format!(
                "Spaceman {ver} ({} 채널)",
                translate_or_keep(channel)
            ));
        }
    }
    if let Some(channel) = src.strip_prefix("Switch to ")
        && !channel.starts_with("workspace")
        && !channel.starts_with("a named")
    {
        return Some(format!("{} 채널로 전환", translate_or_keep(channel)));
    }

    // General › Accessibility permission
    if let Some(perm) = src
        .strip_prefix("Requires ")
        .and_then(|s| s.strip_suffix(" permission"))
    {
        return Some(format!("{} 권한이 필요합니다", translate_or_keep(perm)));
    }

    // Layout › Floating windows
    if let Some(pair) = src.strip_suffix("% of the screen") {
        return Some(format!("화면의 {pair}%"));
    }
    if let Some(filter) = src
        .strip_prefix("Windows titled “")
        .and_then(|s| s.strip_suffix('”'))
    {
        return Some(format!("제목이 “{filter}”인 창"));
    }

    // Layout › Per workspace
    if let Some(mode) = src
        .strip_prefix("Follows New windows (")
        .and_then(|s| s.strip_suffix(')'))
    {
        return Some(format!("새 창 설정 따름 ({})", translate_or_keep(mode)));
    }
    if let Some(cap) = src
        .strip_prefix("Follows Wide displays (")
        .and_then(|s| s.strip_suffix(')'))
    {
        return Some(format!(
            "와이드 디스플레이 설정 따름 ({})",
            translate_or_keep(cap)
        ));
    }

    // Workspaces & Displays
    if let Some(rest) = src.strip_prefix("Workspace ") {
        return Some(format!("워크스페이스 {rest}"));
    }
    if let Some(num) = src.strip_prefix("Display ")
        && num.chars().all(|c| c.is_ascii_digit())
    {
        return Some(format!("디스플레이 {num}"));
    }
    if let Some(prefix) = src.strip_suffix(" · Default for 1–5") {
        return Some(format!("{} · 1–5 기본", translate_or_keep(prefix)));
    }
    if let Some(prefix) = src.strip_suffix(" · Default for 6–10") {
        return Some(format!("{} · 6–10 기본", translate_or_keep(prefix)));
    }
    if let Some(name) = src.strip_prefix("Default: ") {
        return Some(format!("기본값: {}", translate_or_keep(name)));
    }
    if let Some(rest) = src.strip_prefix("Launches ") {
        if let Some((app, note)) = rest.split_once(" · ") {
            return Some(format!("{app} 실행 · {}", translate_or_keep(note)));
        }
        return Some(format!("{rest} 실행"));
    }
    if let Some(names) = src.strip_prefix("Launch on switch: ") {
        return Some(format!("전환 시 실행: {names}"));
    }
    if let Some(names) = src
        .strip_prefix("Opens ")
        .and_then(|s| s.strip_suffix(" when switching here if closed"))
    {
        return Some(format!(
            "이 워크스페이스로 전환할 때 닫혀 있으면 {names} 실행"
        ));
    }

    // Shortcuts › Workspace ranges & actions
    if let Some(rest) = src.strip_prefix("Switch to workspace ") {
        return Some(format!("워크스페이스 {rest} 전환"));
    }
    if let Some(rest) = src.strip_prefix("Move window to workspace ") {
        return Some(format!("워크스페이스 {rest} 창 이동"));
    }
    if let Some(rest) = src.strip_prefix("Switch workspace ") {
        return Some(format!("워크스페이스 {rest} 전환"));
    }
    if let Some(occupant) = src.strip_prefix("Used by ") {
        return Some(format!("{}에서 사용 중", translate_or_keep(occupant)));
    }
    if let Some(label) = src.strip_prefix("Change shortcut, ") {
        return Some(format!("단축키 변경, {}", translate_or_keep(label)));
    }
    if let Some(caps) = src.strip_prefix("Still runs ") {
        return Some(format!("현재 {caps} 실행 중"));
    }
    if let Some(note) = src.strip_prefix("defaults = false in config.toml · ") {
        return Some(format!(
            "config.toml에서 defaults = false · {}",
            translate_or_keep(note)
        ));
    }

    // Shortcuts › Secure Input badges
    if let Some(app) = src
        .strip_prefix("Paused by ")
        .and_then(|s| s.strip_suffix(" (Secure Input)"))
    {
        return Some(format!("{app} 때문에 일시 중지됨 (보안 입력)"));
    }
    if let Some(app) = src
        .strip_prefix("Paused by Secure Input (reported: ")
        .and_then(|s| s.strip_suffix(')'))
    {
        return Some(format!("보안 입력으로 일시 중지됨 (감지됨: {app})"));
    }
    if let Some(app) = src
        .strip_prefix("Active during Secure Input (reported: ")
        .and_then(|s| s.strip_suffix(')'))
    {
        return Some(format!("보안 입력 중에도 활성 (감지됨: {app})"));
    }
    if let Some(app) = src
        .strip_prefix("Active during Secure Input (")
        .and_then(|s| s.strip_suffix(')'))
    {
        return Some(format!("보안 입력 중에도 활성 ({app})"));
    }

    // Shortcuts › Trackpad swipe distance
    if let Some(pct) = src
        .strip_prefix("Custom: ")
        .and_then(|s| s.strip_suffix("% of trackpad width (config.toml)"))
    {
        return Some(format!("사용자 지정: 트랙패드 너비의 {pct}% (config.toml)"));
    }
    if let Some(pct) = src.strip_suffix("% of trackpad width") {
        return Some(format!("트랙패드 너비의 {pct}%"));
    }

    // Labs › Window overlay dynamic modifier chord
    if let Some(chord) = src
        .strip_prefix("Hold ")
        .and_then(|s| s.strip_suffix(" over a window to move, float, pin, or swap it"))
    {
        return Some(format!(
            "창 위에서 {chord}를 누른 채 이동, 플로팅, 고정 또는 교환합니다"
        ));
    }

    // Rules › Chips, tooltips & filter sheet heading
    if let Some(name) = src.strip_suffix(" · ignored") {
        return Some(format!("{name} · 무시됨"));
    }
    if let Some(name) = src.strip_suffix(" · pinned") {
        return Some(format!("{name} · 고정됨"));
    }
    if let Some(name) = src.strip_suffix(" · tiled") {
        return Some(format!("{name} · 타일"));
    }
    if let Some((name, title)) = src
        .strip_suffix('”')
        .and_then(|s| s.split_once(", windows titled “"))
    {
        return Some(format!("{name}, 제목이 “{title}”인 창"));
    }
    if let Some((name, part)) = src
        .strip_suffix('”')
        .and_then(|s| s.split_once(", windows whose title contains “"))
    {
        return Some(format!("{name}, 제목에 “{part}” 포함 창"));
    }
    if let Some((name, ws)) = src.split_once(" on workspace ") {
        return Some(format!("워크스페이스 {ws}의 {name}"));
    }
    if let Some(name) = src.strip_suffix(" floating") {
        return Some(format!("{name} 플로팅"));
    }
    if let Some(name) = src.strip_suffix(" pinned") {
        return Some(format!("{name} 고정"));
    }
    if let Some(name) = src.strip_suffix(" tiled") {
        return Some(format!("{name} 타일"));
    }
    if let Some(name) = src.strip_suffix(" ignored") {
        return Some(format!("{name} 무시"));
    }

    // Activity pane
    translate_activity(src)
}

fn translate_activity(src: &str) -> Option<String> {
    if let Some(list) = src.strip_prefix("Automatic tiling · Workspaces ") {
        return Some(format!("자동 타일링 · 워크스페이스 {list}"));
    }
    if let Some(perm) = src
        .strip_prefix("Paused · ")
        .and_then(|s| s.strip_suffix(" permission required"))
    {
        return Some(format!(
            "일시 중지됨 · {} 권한이 필요합니다",
            translate_or_keep(perm)
        ));
    }
    if let Some(ver) = src
        .strip_prefix("Agent started (v")
        .and_then(|s| s.strip_suffix(')'))
    {
        return Some(format!("에이전트 시작됨 (v{ver})"));
    }
    if let Some((state, rest)) = src.split_once(" · ")
        && let Some((slots, rest)) = rest.split_once(" slots, ")
        && let Some((parked, rest)) = rest.split_once(" parked, ")
        && let Some(apps) = rest.strip_suffix(" apps in memory")
    {
        return Some(format!(
            "{} · 슬롯 {slots}개, 보관된 창 {parked}개, 기억된 앱 {apps}개",
            translate_or_keep(state)
        ));
    }
    if let Some(count) = src.strip_prefix("Restored ").and_then(|s| {
        s.strip_suffix(" parked windows")
            .or_else(|| s.strip_suffix(" parked window"))
    }) {
        return Some(format!("보관된 창 {count}개 복원됨"));
    }
    if let Some(count) = src.strip_prefix("Window restore had ").and_then(|s| {
        s.strip_suffix(" failures")
            .or_else(|| s.strip_suffix(" failure"))
    }) {
        return Some(format!("창 복원 실패 {count}건"));
    }
    if let Some(rest) = src.strip_prefix("Recalled ")
        && let Some((app, ws)) = rest.split_once(" to Workspace ")
    {
        return Some(format!("{app} · 워크스페이스 {ws} 위치 복원"));
    }
    if let Some(rest) = src.strip_prefix("Matched remembered ")
        && let Some((mode, bundle)) = rest
            .strip_suffix(')')
            .and_then(|s| s.split_once(" placement ("))
    {
        let mode_ko = match mode {
            "floating" => "플로팅",
            "tiled" => "타일",
            other => other,
        };
        return Some(format!("기억된 {mode_ko} 배치와 일치함 ({bundle})"));
    }
    if let Some(rest) = src.strip_prefix("Hand-moved ")
        && let Some((app, places)) = rest.split_once(" from ")
        && let Some((from, to)) = places.split_once(" to ")
    {
        return Some(format!("{app} 수동 이동 ({from} → {to})"));
    }
    if let Some(source) = src.strip_prefix("Originally ") {
        return Some(format!("원래 배치: {source}"));
    }
    if let Some(rest) = src.strip_prefix("Resolved ")
        && let Some((kind, app)) = rest.split_once(": ")
    {
        return Some(format!("{} 해결됨: {app}", translate_or_keep(kind)));
    }
    if let Some(dur) = src.strip_prefix("Settled after ") {
        return Some(format!("{dur} 후 안정됨"));
    }
    if let Some(app) = src
        .strip_prefix("Held by ")
        .and_then(|s| s.strip_suffix(". ⌃⌥ and ⌘⌥ shortcuts keep working."))
    {
        return Some(format!(
            "{app}에서 사용 중입니다. ⌃⌥ 및 ⌘⌥ 단축키는 계속 작동합니다."
        ));
    }
    if let Some((recalled_part, moved_part)) = src.split_once(" recalled on relaunch · ")
        && let Some(recalled) = recalled_part
            .strip_suffix(" windows")
            .or_else(|| recalled_part.strip_suffix(" window"))
        && let Some(moved) = moved_part.strip_suffix(" hand-moved within 2m")
    {
        return Some(format!(
            "재실행 시 {recalled}개 창 복원 · 2분 내 수동 이동 {moved}건"
        ));
    }
    if let Some((starts_part, restores_part)) = src.split_once(" · ")
        && let Some(starts) = starts_part
            .strip_suffix(" starts")
            .or_else(|| starts_part.strip_suffix(" start"))
    {
        let (restores_raw, failed) = if let Some((head, tail)) = restores_part
            .strip_suffix(" failed)")
            .and_then(|s| s.split_once(" ("))
        {
            (head, Some(tail))
        } else {
            (restores_part, None)
        };
        if let Some(restores) = restores_raw
            .strip_suffix(" restores")
            .or_else(|| restores_raw.strip_suffix(" restore"))
        {
            return Some(match failed {
                Some(f) => format!("시작 {starts}회 · 복원 {restores}회 ({f}건 실패)"),
                None => format!("시작 {starts}회 · 복원 {restores}회"),
            });
        }
    }
    if let Some(count) = src.strip_suffix(" events")
        && count.chars().all(|c| c.is_ascii_digit())
    {
        return Some(format!("이벤트 {count}건"));
    }
    if let Some(age) = src.strip_prefix("Last saved ") {
        return Some(format!("마지막 저장: {}", translate_or_keep(age)));
    }
    if let Some(n) = src.strip_suffix("s ago")
        && n.chars().all(|c| c.is_ascii_digit())
    {
        return Some(format!("{n}초 전"));
    }
    if let Some(n) = src.strip_suffix("m ago")
        && n.chars().all(|c| c.is_ascii_digit())
    {
        return Some(format!("{n}분 전"));
    }
    if let Some(n) = src.strip_suffix("h ago")
        && n.chars().all(|c| c.is_ascii_digit())
    {
        return Some(format!("{n}시간 전"));
    }
    None
}
