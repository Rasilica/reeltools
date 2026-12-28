<h1 align="center">reeltools</h1>
<p align="center">Rust 도구 8개로 오디오와 이미지 프레임을 기기에서 처리합니다.</p>
<p align="center">
  <img alt="release v0.1.0" src="https://img.shields.io/badge/release-v0.1.0-087f70?style=flat-square">
  <img alt="license MIT" src="https://img.shields.io/badge/license-MIT-526378?style=flat-square">
  <img alt="language Rust" src="https://img.shields.io/badge/language-Rust-3568a5?style=flat-square">
  <img alt="target WASM" src="https://img.shields.io/badge/target-WASM-7857a2?style=flat-square">
</p>
<p align="center">
  <a href="https://rasilica.github.io/reeltools/"><img src="docs/demo.png" width="540" alt="reeltools · Rust 도구 8개로 오디오와 이미지 프레임을 기기에서 처리합니다."></a>
</p>
<p align="center">
  <strong><a href="https://rasilica.github.io/reeltools/">데모 실행</a></strong> ·
  <a href="https://github.com/Rasilica/reeltools/releases/tag/v0.1.0">다운로드</a> ·
  <a href="README.md">English</a>
</p>

f32le 오디오나 RGBA8 프레임을 다루는 개발자를 위한 도구입니다. 내장 예제로 시작하세요.

```sh
cargo install --git https://github.com/Rasilica/reeltools --tag v0.1.0 --locked reeltools
```

## 바로 사용하기

압축을 푼 폴더에서 **reeltools.html**을 열면 8초짜리 예제의 무음 두 구간이 보입니다. 왼쪽 메뉴나 휴대폰 화면 상단에서 다른 도구를 선택해 보세요. 이미지 도구에는 색상 예제가 있습니다. 소리는 재생하지 않습니다.

**파일 선택**을 누르고 원본의 샘플 레이트와 채널 수 또는 화면 크기를 입력한 뒤 실행하세요. 형식 정보가 파일에 들어 있지 않으므로 값을 직접 확인해야 합니다. 저장 링크를 눌러 결과를 받습니다. 32 MiB를 넘는 PCM·RGBA 출력은 파일에 직접 쓰는 브라우저 기능이 필요합니다. 지원하지 않으면 아래 CLI를 사용하세요. 무음·피크 분석에는 이 제한이 없습니다.

- 오디오는 헤더 없는 리틀 엔디언 32비트 실수 PCM(`f32le`)입니다. 한 시점의 모든 채널을 차례로 기록합니다. 100~768,000 Hz, 1~32채널을 받습니다.
- 이미지는 한 픽셀을 빨강·초록·파랑·알파 각 1바이트로 표현하는 RGBA8입니다. 색에 알파를 미리 곱하지 않으며 행 사이에 여백이 없습니다. 같은 크기의 프레임을 연속으로 넣을 수 있습니다. 각 변은 최대 16,384픽셀, 한 프레임은 최대 6,400만 픽셀입니다.
- MP4·MP3·WAV·PNG 같은 파일은 먼저 원시 데이터로 디코딩해야 합니다. 확장자만 바꿔서는 사용할 수 없습니다.

## 명령줄

아래 예시는 압축을 푼 폴더에서 실행합니다. 소스로 빌드했다면 `./reeltools` 대신 `./target/release/reeltools`를 사용하세요. 출력은 새 파일에 저장하세요. 셸의 `>`는 실행 전에 대상 파일을 비웁니다. 명령이 실패하면 부분 출력은 버리세요.

```sh
./reeltools silence 48000 2 < voice.f32le
./reeltools peak 48000 2 < voice.f32le
./reeltools normalize 48000 2 voice.f32le > normalized.f32le
./reeltools gate 48000 2 < voice.f32le > gated.f32le
./reeltools duck 48000 2 bed.f32le < voice.f32le > mixed.f32le
./reeltools mosaic 1920 1080 12 100 50 400 300 < frames.rgba > mosaic.rgba
./reeltools blur 1920 1080 8 < frames.rgba > blurred.rgba
./reeltools key 1920 1080 green < frames.rgba > keyed.rgba
```

| 명령 | 동작 |
| --- | --- |
| `silence` | 모든 채널의 절댓값이 0.005 미만인 상태가 1초 이상 이어지면 양끝에 0.15초씩 남깁니다. 시작과 끝의 무음은 제외합니다. 결과는 초 단위 `[[시작,끝],…]` JSON입니다. 음성을 삭제하지 않습니다. |
| `peak` | 가장 큰 샘플의 절댓값과 보정 배율을 구합니다. 예를 들어 `{"peak":0.5,"gain":1.78}`입니다. |
| `normalize` | 지정한 파일을 두 번 읽습니다. 피크 목표는 0.89, 최대 증폭은 8배입니다. 피크가 0.005 미만이면 그대로 둡니다. |
| `gate` | 약 10ms 단위로 RMS가 0.008 미만인 부분의 음량을 부드럽게 4%까지 낮춥니다. |
| `duck` | 같은 형식의 배경음을 원음과 합칩니다. 원음 RMS가 0.02 이상이면 배경음 목표를 25%로 낮춥니다. 배경음이 짧으면 남은 부분을 무음으로 채우고 길면 원음 길이에 맞춰 끝냅니다. |
| `mosaic` | 픽셀 단위 타일 크기를 지정합니다. 타일의 평균 RGB를 적용하고 알파를 유지합니다. |
| `blur` | 픽셀 단위 반경을 지정합니다. 가로·세로 평균을 내며 지정 영역 밖은 읽지 않습니다. |
| `key` | `green` 또는 `blue`가 다른 두 색보다 얼마나 강한지에 따라 알파를 줄입니다. |

이미지 명령 끝의 `X Y 너비 높이`는 왼쪽 위가 원점인 선택 영역입니다. 생략하면 전체에 적용합니다. HTML에서도 **선택 영역에만 적용**을 켜고 좌표와 크기를 입력할 수 있습니다. 미리보기는 첫 프레임입니다. CLI는 오디오를 4,096프레임씩 읽고 이미지는 한 번에 한 프레임을 처리합니다. 흐림에는 추가로 한 줄 분량의 공간을 씁니다.

## 도구

**오디오** · 무음 탐지, 피크 측정, 음량 보정, 잡음 억제, 배경음 자동 조절

**프레임** · 모자이크, 흐림, 크로마키

## Rust와 브라우저에서 사용하기

`src/main.rs` → `src/lib.rs` ← `web/`

JavaScript에서 사용하려면 릴리스에서 `reeltools-0.1.0.tgz`를 받아 `npm install ./reeltools-0.1.0.tgz`로 설치하고 `reeltools`에서 `loadReelTools`를 가져옵니다. WASM은 모듈 옆에 두거나 바이트를 직접 전달하세요. 저장소에서 패키지를 만들려면 웹 빌드 후 `npm pack`을 실행합니다.

Cargo에서 `reeltools = { path = "reeltools" }`로 소스 폴더를 지정합니다. `Analysis::push`의 첫 인자는 초가 아닌 시작 샘플 프레임입니다. 입력이 끊기거나 유효하지 않은 샘플을 만나면 그 지점을 가로질러 무음을 판정하지 않습니다. `audio::peak`로 블록 하나의 피크를 확인할 수 있습니다.

```rust
use reeltools::audio::{Analysis, Format};
use reeltools::pixels::{Effect, Filter, Size};

fn main() -> std::io::Result<()> {
    let mut analysis = Analysis::new(Format::new(48_000, 2)?);
    let pcm = [0.25, -0.5];
    analysis.push(0, &pcm, |gap| println!("{} {}", gap.from, gap.to))?;
    assert_eq!(analysis.peak(), 0.5);

    let mut frame = [0, 255, 0, 255];
    Filter::new(Size::new(1, 1)?, None, Effect::GreenKey)?.apply(&mut frame)?;
    assert_eq!(frame[3], 0);
    Ok(())
}
```

브라우저 앱에 `reeltools.mjs`와 `reeltools.wasm` 파일을 나란히 복사하세요. 기본 로더는 모듈 옆의 WASM을 읽습니다. 바이트를 이미 갖고 있다면 `loadReelTools(bytes)`로 전달합니다. 아래에서 `pcm`과 `background`는 같은 길이의 `Float32Array`, `rgba`는 한 프레임의 `Uint8Array` 또는 `Uint8ClampedArray`입니다.

```js
import { loadReelTools } from './reeltools.mjs'

const tools = await loadReelTools()
const scan = tools.audio(48000, 2)
const gaps = scan.scan(pcm)
const fixed = tools.audio(48000, 2, { gain: scan.gain }).process(pcm)
const fx = tools.audio(48000, 2, { gate: true, duck: true })
const mixed = fx.process(pcm, background)
const mask = tools.filter(1920, 1080, 'blur', 8, [100, 50, 400, 300])
const blurred = mask(rgba)
```

`scan`은 이번 입력에서 끝난 구간을 반환합니다. 보정할 때는 전체 원음을 먼저 분석한 뒤 두 번째로 읽으며 같은 배율을 적용하세요. 한 스트림은 같은 분석기와 믹서를 재사용합니다. 긴 배열은 내부에서 4,096프레임씩 나눕니다. 게이트와 더킹을 CLI와 동일하게 맞추려면 마지막을 제외한 호출마다 4,096의 배수로 프레임을 넘기세요. `process(pcm, background, out)`와 `mask(rgba, out)`에 결과 버퍼를 넘겨 재사용할 수 있습니다. PCM 입력과 출력이 일부만 겹치면 거절합니다. 전체가 같은 버퍼는 허용합니다.

## 소스에서 빌드하고 검사하기

소스 루트에서 실행합니다. Rust 2024 에디션과 표준 라이브러리를 사용합니다. 웹 빌드에는 `wasm32-unknown-unknown` 타깃을 미리 설치하세요. Node.js 22 이상은 웹 테스트에만 필요합니다. 마지막 명령은 Playwright와 Chrome·Firefox·WebKit이 설치된 환경에서 실행합니다.

```sh
cargo build --release --locked --offline
cargo test --release --workspace --locked --offline
cargo build --release --locked --offline -p reeltools-web --target wasm32-unknown-unknown
cargo run --release --locked --offline --example pack
node --test tests/web.mjs
node --test --test-concurrency=1 tests/browser.mjs tests/page.mjs
```

CLI는 `target/release/reeltools`, HTML과 웹 모듈은 `target/browser/`에 생성됩니다. HTML은 파일 하나만 이동해도 작동합니다.

## 실측과 재현

Apple M4 Pro, macOS 27.3.1에서 10분 길이의 48 kHz 스테레오 합성 f32le 230.4 MB를 같은 표준 입력으로 읽었습니다. 1회 예열 후 순서를 바꿔 가며 7회 실행했습니다. 각 수치는 프로세스 시작을 포함한 경과 시간과 `/usr/bin/time -l`로 얻은 최대 상주 메모리의 중앙값입니다.

| 작업 | reeltools | FFmpeg 7.1 |
| --- | --- | --- |
| 무음 검출 | 49.13 ms · 1.73 MiB | 67.63 ms · 19.27 MiB |
| 피크 측정 | 24.12 ms · 1.73 MiB | 130.61 ms · 16.62 MiB |

FFmpeg에는 `silencedetect`와 최솟값·최댓값만 계산하는 `astats`를 적용하고 PCM 출력은 버렸습니다. 매번 120개 구간의 경계와 피크를 기준값으로 확인했습니다. reeltools의 0.15초 여백을 반영합니다. 측정은 이 입력과 명령에 한정되며 압축 파일 디코딩이나 웹 페이지 전체의 성능을 나타내지 않습니다. macOS와 FFmpeg를 준비하고 릴리스 빌드 후 다음 명령으로 재현합니다.

```sh
rustc --edition=2024 -O bench/compare.rs -o target/compare
target/compare
```

[MIT 라이선스](LICENSE)
