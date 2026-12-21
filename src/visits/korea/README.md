# B150 · 대한민국 행정구역 경계

INN 방문 통계의 국내 확대 지도에 쓰는 자료입니다. 행정동 기준이며 해안선과 경계를 단순화했습니다. 화면에서 위치를 가늠하는 용도입니다. IP 주소와 좌표의 대응 정보, 방문 기록, 도로나 상점은 들어 있지 않습니다.

## 출처와 재배포

[원자료 제공자가 지정한 출처 문구](NOTICE.txt)를 앱과 함께 배포합니다.

- 원자료는 통계청 [통계지리정보서비스(SGIS)](https://sgis.mods.go.kr/)가 [공공누리 제1유형](https://www.kogl.or.kr/info/licenseType1.do)으로 공개한 행정동 경계입니다. [SGIS 저작권 정책](https://link.mods.go.kr/jsp/member/copyright.jsp)을 따릅니다.
- [vuski/admdongkor 2026년 10월 1일판](https://github.com/vuski/admdongkor/tree/078ef4ac13b8bfeb215d2eabace49f4fdea71d5e/ver20261001)은 원자료를 보정하고 행정동 변경 이력과 코드를 반영했습니다. [데이터 이용 조건](https://github.com/vuski/admdongkor/blob/078ef4ac13b8bfeb215d2eabace49f4fdea71d5e/LICENSE-DATA)은 [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/deed.ko)입니다.
- INN은 일부 도형의 겹침을 정리하고 인접한 면의 경계를 함께 단순화했습니다. 읍·면·동을 합쳐 시군구와 시도 경계를 구하고 지명을 표시할 위치를 계산했습니다. 경위도를 정수 좌표로 바꿔 SVG 경로와 지명 목록을 JSON으로 저장했습니다.
- 이 폴더의 가공한 경계 JSON도 [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/)으로 제공합니다. 재배포 시 SGIS와 vuski의 출처, 이용 조건 링크, 가공 사실을 유지하고 추가 변경 사항을 알리세요. 이 데이터에 별도의 이용 제한을 더하지 마세요. 앱에서는 [KoreaCredit.svelte](../KoreaCredit.svelte)가 출처와 이용 조건을 보여 줍니다. 자료의 정확성을 보증하지 않으며 가공상의 오류에 대해 SGIS는 책임지지 않습니다.

## 다시 만드는 방법

일반 앱 빌드는 이 폴더의 JSON을 사용합니다. 지도를 갱신할 때만 아래 절차를 실행합니다.

1. [원본 GeoJSON](https://raw.githubusercontent.com/vuski/admdongkor/078ef4ac13b8bfeb215d2eabace49f4fdea71d5e/ver20261001/HangJeongDong_ver20261001.geojson)을 작업 폴더 밖에 내려받습니다. SHA-256은 `843ece3a0b3429742cd4a1b699cc13987a88b5e5401f382e7fdaaa194ea5e605`입니다.
2. INN 저장소 루트에서 Python 3.11 가상 환경으로 다음을 실행합니다. 마지막 인수는 내려받은 파일 경로입니다.

```sh
python -m pip install numpy==2.3.5 shapely==2.1.2
python tools/visit_korea.py ../HangJeongDong_ver20261001.geojson
npm test
```

3. [생성기](../../../tools/visit_korea.py)는 입력 해시와 단위 개수, 도형 유효성, 경계 공유, 면적 변화를 확인한 뒤 저장합니다. 다른 판을 쓸 때는 출처와 허용 조건, 날짜, 코드 체계, 개수, 남은 이전 판 파일 및 앱의 출처 표시를 함께 검토합니다.
4. `index.json`은 시도 범위와 지명입니다. `regions/`는 시도별 시군구 도형과 경계선, `towns/`는 시군구 코드로 묶은 읍·면·동 도형과 지명입니다. 좌표의 원점은 동경 124도, 북위 39도이고 한 칸은 0.00001도입니다. 오른쪽과 아래로 증가합니다. `point`의 세 번째 값은 이름이 겹칠 때 우선순위에 쓰는 내접원 반지름입니다.
5. [지도 검사](../../../tests/visit-map.test.mjs)와 [Windows 앱 검사](../../../tests/windows_visits.py)로 범위, 확대, 실제 행정구역 위로 포인터를 옮겼을 때의 지명, 외부 요청 여부를 확인합니다.
