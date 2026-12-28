# Образ сборки APK для «Городка с почтой».
#
# Все версии названы явно, чтобы сборка повторялась. Образ ничего не знает о
# компьютере, на котором собран: исходники и папка ключа подключаются при запуске.
#
# Сборка образа:  docker build -t gorodok-apk docker/
# Запуск сборки:  scripts/sborka-apk.sh

FROM ubuntu:24.04

ARG RUST_VERSION=1.100.1
ARG CMDLINE_TOOLS=13114758
ARG ANDROID_PLATFORM=35
ARG BUILD_TOOLS=35.0.0
ARG NDK=r27c
# Коммит cargo-quad-apk: версия 0.1.4 из crates.io не знает новых NDK.
ARG QUAD_APK_REV=d411c8fe1c08339e46d7dc6b40ac04ea5e3a01b6
# Контрольные суммы архивов Google. Пустая строка означает «только показать сумму»;
# после первой сборки суммы вписываются сюда.
ARG CMDLINE_TOOLS_SHA256=""
ARG NDK_SHA256=""

ENV DEBIAN_FRONTEND=noninteractive
RUN apt-get update && apt-get install -y --no-install-recommends \
        ca-certificates curl unzip zip git build-essential pkg-config libssl-dev \
        openjdk-17-jdk-headless \
    && rm -rf /var/lib/apt/lists/*

ENV RUSTUP_HOME=/opt/rustup CARGO_HOME=/opt/cargo PATH=/opt/cargo/bin:$PATH
RUN curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal \
        --default-toolchain ${RUST_VERSION} \
        --target aarch64-linux-android --target x86_64-linux-android \
    && rustc --version
# Версия Rust задана образом: файл rust-toolchain.toml из исходников не заставит
# rustup что-то докачивать при каждой сборке.
ENV RUSTUP_TOOLCHAIN=${RUST_VERSION}
# Не больше четырёх заданий компилятора сразу: иначе на компьютере с многими ядрами
# сборка упаковщика не уложится в предел памяти.
ENV CARGO_BUILD_JOBS=4

ENV ANDROID_HOME=/opt/android-sdk
RUN mkdir -p ${ANDROID_HOME}/cmdline-tools && cd /tmp \
    && curl -sSfL -o tools.zip https://dl.google.com/android/repository/commandlinetools-linux-${CMDLINE_TOOLS}_latest.zip \
    && sha256sum tools.zip \
    && if [ -n "${CMDLINE_TOOLS_SHA256}" ]; then echo "${CMDLINE_TOOLS_SHA256}  tools.zip" | sha256sum -c -; fi \
    && unzip -q tools.zip && mv cmdline-tools ${ANDROID_HOME}/cmdline-tools/latest && rm tools.zip
RUN yes | ${ANDROID_HOME}/cmdline-tools/latest/bin/sdkmanager --licenses > /dev/null \
    && ${ANDROID_HOME}/cmdline-tools/latest/bin/sdkmanager \
        "platform-tools" "platforms;android-${ANDROID_PLATFORM}" "build-tools;${BUILD_TOOLS}" > /dev/null \
    && ls ${ANDROID_HOME}/build-tools ${ANDROID_HOME}/platforms

RUN cd /tmp \
    && curl -sSfL -o ndk.zip https://dl.google.com/android/repository/android-ndk-${NDK}-linux.zip \
    && sha256sum ndk.zip \
    && if [ -n "${NDK_SHA256}" ]; then echo "${NDK_SHA256}  ndk.zip" | sha256sum -c -; fi \
    && unzip -q ndk.zip -d /opt && rm ndk.zip
ENV NDK_HOME=/opt/android-ndk-${NDK}

# Упаковщик сам пишет в манифест, при каких переменах Android не заводит окно игры заново, и
# называет только три. Тёмная тема по расписанию, клавиатура по Bluetooth или другой шрифт
# тогда роняют игру: второго окна движок не выносит. Добавить свойство через настройки
# упаковщика нельзя, поэтому строка дополняется в его исходнике.
ARG PEREMENY="orientation|keyboardHidden|screenSize|smallestScreenSize|screenLayout|keyboard|navigation|touchscreen|uiMode|density|fontScale|fontWeightAdjustment|locale|layoutDirection|grammaticalGender|colorMode|mcc|mnc"
RUN git clone -q https://github.com/not-fl3/cargo-quad-apk /tmp/upakovshchik && cd /tmp/upakovshchik \
    && git checkout -q ${QUAD_APK_REV} \
    && sed -i "s/orientation|keyboardHidden|screenSize/${PEREMENY}/" src/ops/build.rs \
    && grep -qF "configChanges=\"${PEREMENY}\"" src/ops/build.rs \
    && cargo install --locked --path . \
    && cd / && rm -rf /tmp/upakovshchik /opt/cargo/registry /opt/cargo/git

ENV PATH=${ANDROID_HOME}/build-tools/${BUILD_TOOLS}:${ANDROID_HOME}/platform-tools:$PATH
WORKDIR /src
