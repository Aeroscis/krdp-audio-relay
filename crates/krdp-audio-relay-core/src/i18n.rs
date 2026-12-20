//! UI language list, locale detection and translations for the NSH GUIs.
//!
//! English strings are the lookup keys; Chinese is passed through directly from
//! the call sites and every other supported language comes from the table
//! below.

/// Languages shown in the GUI combobox, in display order.
pub const UI_LANGUAGES: &[(&str, &str)] = &[
    ("zh", "中文"),
    ("en", "English"),
    ("ja", "日本語"),
    ("de", "Deutsch"),
    ("fr", "Français"),
    ("it", "Italiano"),
    ("es", "Español"),
    ("ko", "한국어"),
];

/// Native display name of a supported UI language.
pub fn ui_language_name(code: &str) -> &'static str {
    UI_LANGUAGES
        .iter()
        .find(|(c, _)| *c == code)
        .map(|(_, name)| *name)
        .unwrap_or("English")
}

/// Canonical language code if `code` is one of the supported languages.
pub fn normalize_ui_language(code: &str) -> Option<&'static str> {
    let code = code.trim().to_ascii_lowercase();
    UI_LANGUAGES
        .iter()
        .map(|(c, _)| *c)
        .find(|c| *c == code)
}

/// Map a locale identifier such as `zh_CN.UTF-8`, `ja-JP` or `de_DE` to one
/// of the supported language codes. Returns `None` for `C`, `POSIX` and
/// unsupported locales.
pub fn language_from_locale(locale: &str) -> Option<&'static str> {
    let lower = locale.trim().to_ascii_lowercase();
    if lower.is_empty() {
        return None;
    }
    // Strip modifiers/encodings first, then the territory (`zh_CN` -> `zh`).
    let base = lower.split(['.', '@']).next().unwrap_or("");
    let language = base.split(['_', '-']).next().unwrap_or("");
    match language {
        "zh" => Some("zh"),
        "en" => Some("en"),
        "ja" => Some("ja"),
        "de" => Some("de"),
        "fr" => Some("fr"),
        "it" => Some("it"),
        "es" => Some("es"),
        "ko" => Some("ko"),
        _ => None,
    }
}

/// Language selected on startup when the user has not saved an explicit
/// choice: the system locale, falling back to English.
pub fn detect_ui_language() -> &'static str {
    if let Some(locale) = sys_locale::get_locale() {
        if let Some(code) = language_from_locale(&locale) {
            return code;
        }
    }
    // `sys-locale` normally covers this; keep an explicit env fallback for
    // unusual Linux setups where it reports `C` while the user set LANGUAGE.
    for var in ["LANGUAGE", "LC_ALL", "LC_MESSAGES", "LANG"] {
        if let Ok(value) = std::env::var(var) {
            for part in value.split(':') {
                if let Some(code) = language_from_locale(part) {
                    return code;
                }
            }
        }
    }
    "en"
}

/// Look up `en`'s translation for `lang`; `zh` is already supplied by the
/// caller and `en` is the key for the remaining languages.
pub fn ui_text(lang: &str, zh: &'static str, en: &'static str) -> &'static str {
    let index = match lang {
        "zh" => return zh,
        "en" => return en,
        "ja" => 0,
        "de" => 1,
        "fr" => 2,
        "it" => 3,
        "es" => 4,
        "ko" => 5,
        _ => return en,
    };
    TRANSLATIONS
        .iter()
        .find(|(key, _)| *key == en)
        .map(|(_, values)| values[index])
        .unwrap_or(en)
}

/// Translation rows: `(English key, [ja, de, fr, it, es, ko])`.
const TRANSLATIONS: &[(&str, [&str; 6])] = &[
    ("About", ["概要", "Über", "À propos", "Informazioni", "Acerca de", "정보"]),
    ("Back", ["戻る", "Zurück", "Retour", "Indietro", "Volver", "뒤로"]),
    ("Close", ["閉じる", "Schließen", "Fermer", "Chiudi", "Cerrar", "닫기"]),
    ("Software version", ["ソフトウェアバージョン", "Softwareversion", "Version du logiciel", "Versione software", "Versión del software", "소프트웨어 버전"]),
    ("Project URL", ["プロジェクトURL", "Projekt-URL", "URL du projet", "URL del progetto", "URL del proyecto", "프로젝트 URL"]),
    ("UI framework", ["UIフレームワーク", "UI-Framework", "Framework d’interface", "Framework UI", "Framework de interfaz", "UI 프레임워크"]),
    ("Transport", ["転送プロトコル", "Transport", "Transport", "Trasporto", "Transporte", "전송"]),
    ("Description", ["機能説明", "Beschreibung", "Description", "Descrizione", "Descripción", "기능 설명"]),
    ("License", ["ライセンス", "Lizenz", "Licence", "Licenza", "Licencia", "라이선스"]),
    (
        "KRdp does not support RDP audio redirection yet. This tool captures a virtual sink on the Linux sender and relays it over LAN TCP for the receiver to play.",
        [
            "KRdp はまだ RDP の音声リダイレクトに対応していません。このツールは Linux 送信側の仮想シンクをキャプチャし、LAN の TCP 経由で受信側に転送して再生します。",
            "KRdp unterstützt noch keine RDP-Audio-Weiterleitung. Dieses Tool erfasst einen virtuellen Sink auf dem Linux-Sender und überträgt ihn per LAN-TCP zur Wiedergabe an den Empfänger.",
            "KRdp ne prend pas encore en charge la redirection audio RDP. Cet outil capture un sink virtuel sur le côté Linux et le transmet par TCP sur le LAN au récepteur pour la lecture.",
            "KRdp non supporta ancora il reindirizzamento audio RDP. Questo strumento acquisisce un sink virtuale sul sender Linux e lo inoltra via TCP sulla LAN al ricevitore per la riproduzione.",
            "KRdp aún no admite la redirección de audio RDP. Esta herramienta captura un sink virtual en el emisor Linux y lo retransmite por TCP en la LAN al receptor para su reproducción.",
            "KRdp는 아직 RDP 오디오 리디렉션을 지원하지 않습니다. 이 도구는 Linux 송신측의 가상 싱크를 캡처하여 LAN TCP로 수신측에 전달해 재생합니다.",
        ],
    ),
    ("Sender", ["送信側", "Sender", "Émetteur", "Mittente", "Emisor", "송신측"]),
    ("Receiver", ["受信側", "Empfänger", "Récepteur", "Ricevitore", "Receptor", "수신측"]),
    ("Sender config GUI", ["送信側設定 GUI", "Sender-Konfigurations-GUI", "Interface de configuration de l’émetteur", "GUI di configurazione del mittente", "GUI de configuración del emisor", "송신측 설정 GUI"]),
    ("Receiver GUI", ["受信側 GUI", "Empfänger-GUI", "Interface du récepteur", "GUI del ricevitore", "GUI del receptor", "수신측 GUI"]),
    ("Show main window", ["メインウィンドウを表示", "Hauptfenster anzeigen", "Afficher la fenêtre principale", "Mostra finestra principale", "Mostrar ventana principal", "기본 창 표시"]),
    ("Quit", ["終了", "Beenden", "Quitter", "Esci", "Salir", "종료"]),
    ("Capture source (monitor)", ["キャプチャ元（モニター）", "Aufnahmequelle (Monitor)", "Source de capture (moniteur)", "Sorgente di acquisizione (monitor)", "Fuente de captura (monitor)", "캡처 소스(모니터)"]),
    (
        "PipeWire/PulseAudio monitor to capture. Default: krdp_audio_relay.monitor (the sender's virtual output device). Route the audio you want to forward to that device in your system mixer.",
        [
            "キャプチャする PipeWire/PulseAudio モニター。既定値は krdp_audio_relay.monitor（送信側仮想出力デバイス）。転送したい音声をシステムミキサーでこの仮想デバイスへルーティングしてください。",
            "Zu erfassender PipeWire/PulseAudio-Monitor. Standard: krdp_audio_relay.monitor (virtuelles Ausgabegerät des Senders). Leiten Sie das zu übertragende Audio im System-Mixer an dieses Gerät.",
            "Moniteur PipeWire/PulseAudio à capturer. Par défaut : krdp_audio_relay.monitor (périphérique de sortie virtuel de l’émetteur). Routez l’audio à transférer vers ce périphérique dans le mixeur système.",
            "Monitor PipeWire/PulseAudio da acquisire. Predefinito: krdp_audio_relay.monitor (dispositivo di output virtuale del mittente). Instrada l’audio da inoltrare su questo dispositivo nel mixer di sistema.",
            "Monitor de PipeWire/PulseAudio que se captura. Predeterminado: krdp_audio_relay.monitor (dispositivo de salida virtual del emisor). Enruta el audio que quieras reenviar a ese dispositivo en el mezclador del sistema.",
            "캡처할 PipeWire/PulseAudio 모니터입니다. 기본값은 krdp_audio_relay.monitor(송신측 가상 출력 장치)입니다. 전달할 오디오를 시스템 믹서에서 이 가상 장치로 라우팅하세요.",
        ],
    ),
    ("Listen address", ["待ち受けアドレス", "Listen-Adresse", "Adresse d’écoute", "Indirizzo di ascolto", "Dirección de escucha", "수신 주소"]),
    (
        "TCP listen address. 0.0.0.0 allows LAN connections; 127.0.0.1 is local loopback only.",
        [
            "TCP の待ち受けアドレス。0.0.0.0 は LAN 接続を許可、127.0.0.1 はローカルループバックのみ。",
            "TCP-Listen-Adresse. 0.0.0.0 erlaubt LAN-Verbindungen; 127.0.0.1 nur lokales Loopback.",
            "Adresse d’écoute TCP. 0.0.0.0 autorise les connexions LAN ; 127.0.0.1 est limité au loopback local.",
            "Indirizzo TCP di ascolto. 0.0.0.0 consente connessioni LAN; 127.0.0.1 solo loopback locale.",
            "Dirección de escucha TCP. 0.0.0.0 permite conexiones LAN; 127.0.0.1 solo loopback local.",
            "TCP 수신 주소입니다. 0.0.0.0은 LAN 연결을 허용하고 127.0.0.1은 로컬 루프백 전용입니다.",
        ],
    ),
    ("Listen port", ["待ち受けポート", "Listen-Port", "Port d’écoute", "Porta di ascolto", "Puerto de escucha", "수신 포트"]),
    (
        "TCP port the receiver connects to, default 47800. Rebinds immediately after saving.",
        [
            "受信側が接続する TCP ポート。既定値は 47800。保存後すぐに待ち受けを再開します。",
            "TCP-Port, mit dem sich der Empfänger verbindet. Standard: 47800. Wird nach dem Speichern sofort neu gebunden.",
            "Port TCP sur lequel le récepteur se connecte. Par défaut : 47800. Réécoute immédiatement après l’enregistrement.",
            "Porta TCP a cui si connette il ricevitore. Predefinita: 47800. Riapre l’ascolto subito dopo il salvataggio.",
            "Puerto TCP al que se conecta el receptor. Predeterminado: 47800. Vuelve a escuchar inmediatamente tras guardar.",
            "수신측이 연결하는 TCP 포트입니다. 기본값은 47800이며 저장 후 즉시 다시 수신 대기합니다.",
        ],
    ),
    ("Codec", ["コーデック", "Codec", "Codec", "Codec", "Códec", "코덱"]),
    (
        "Opus: 10 ms lossy compression, 128 kbps by default, low bandwidth, good for LAN/Wi-Fi. PCM (s16le): uncompressed 48 kHz stereo (~1.5 Mbps), no codec delay, lossless, good for wired LAN.",
        [
            "Opus：10 ms の非可逆圧縮、既定 128 kbps、低帯域で LAN/Wi-Fi 向き。PCM (s16le)：非圧縮 48 kHz ステレオ（約 1.5 Mbps）、符号化遅延なし・可逆、有線 LAN 向き。",
            "Opus: verlustbehaftete 10-ms-Komprimierung, standardmäßig 128 kbps, geringe Bandbreite, gut für LAN/WLAN. PCM (s16le): unkomprimiertes 48-kHz-Stereo (~1,5 Mbps), keine Codec-Verzögerung, verlustfrei, gut für kabelgebundenes LAN.",
            "Opus : compression avec perte de 10 ms, 128 kbps par défaut, faible bande passante, adapté au LAN/Wi-Fi. PCM (s16le) : stéréo 48 kHz non compressée (~1,5 Mbps), sans latence de codec, sans perte, adapté au LAN filaire.",
            "Opus: compressione con perdita da 10 ms, 128 kbps predefiniti, bassa larghezza di banda, adatto a LAN/Wi-Fi. PCM (s16le): stereo 48 kHz non compresso (~1,5 Mbps), nessuna latenza di codec, senza perdita, adatto a LAN cablata.",
            "Opus: compresión con pérdida de 10 ms, 128 kbps por defecto, poco ancho de banda, ideal para LAN/Wi-Fi. PCM (s16le): estéreo 48 kHz sin comprimir (~1,5 Mbps), sin latencia de códec, sin pérdidas, ideal para LAN cableada.",
            "Opus: 10ms 손실 압축, 기본 128kbps, 낮은 대역폭으로 LAN/Wi-Fi에 적합. PCM(s16le): 비압축 48kHz 스테레오(약 1.5Mbps), 코덱 지연 없음, 무손실, 유선 LAN에 적합.",
        ],
    ),
    ("Opus bitrate (bps)", ["Opus ビットレート (bps)", "Opus-Bitrate (bps)", "Débit Opus (bps)", "Bitrate Opus (bps)", "Tasa de bits Opus (bps)", "Opus 비트레이트 (bps)"]),
    (
        "Target Opus bitrate, 6000–510000 bps, default 128000. Ignored when PCM is selected.",
        [
            "Opus の目標ビットレート。範囲 6000–510000 bps、既定 128000。PCM 選択時は無視されます。",
            "Ziel-Bitrate für Opus, 6000–510000 bps, Standard 128000. Wird bei PCM ignoriert.",
            "Débit cible Opus, 6000–510000 bps, 128000 par défaut. Ignoré lorsque PCM est sélectionné.",
            "Bitrate target Opus, 6000–510000 bps, predefinito 128000. Ignorato se è selezionato PCM.",
            "Tasa de bits objetivo de Opus, 6000–510000 bps, 128000 por defecto. Se ignora si se selecciona PCM.",
            "Opus 대상 비트레이트입니다. 범위 6000–510000bps, 기본 128000. PCM 선택 시 무시됩니다.",
        ],
    ),
    ("Running", ["実行中", "Läuft", "En cours", "In esecuzione", "En ejecución", "실행 중"]),
    ("Stopped", ["停止中", "Gestoppt", "Arrêté", "Arrestato", "Detenido", "중지됨"]),
    ("Start sender", ["送信側を起動", "Sender starten", "Démarrer l’émetteur", "Avvia mittente", "Iniciar emisor", "송신측 시작"]),
    ("Stop sender", ["送信側を停止", "Sender stoppen", "Arrêter l’émetteur", "Arresta mittente", "Detener emisor", "송신측 중지"]),
    ("Starting sender…", ["送信側を起動しています…", "Sender wird gestartet…", "Démarrage de l’émetteur…", "Avvio del mittente…", "Iniciando el emisor…", "송신측 시작 중…"]),
    ("Stopping sender…", ["送信側を停止しています…", "Sender wird gestoppt…", "Arrêt de l’émetteur…", "Arresto del mittente…", "Deteniendo el emisor…", "송신측 중지 중…"]),
    ("Save & apply", ["保存して適用", "Speichern & anwenden", "Enregistrer et appliquer", "Salva e applica", "Guardar y aplicar", "저장 및 적용"]),
    ("Saved and applied", ["保存して適用しました", "Gespeichert und angewendet", "Enregistré et appliqué", "Salvato e applicato", "Guardado y aplicado", "저장 및 적용됨"]),
    ("Save failed", ["保存に失敗しました", "Speichern fehlgeschlagen", "Échec de l’enregistrement", "Salvataggio non riuscito", "Error al guardar", "저장 실패"]),
    (
        "Daemon unavailable; config saved to file and applies after start",
        [
            "デーモンが応答しません。設定をファイルに保存しました。起動後に反映されます。",
            "Daemon nicht erreichbar; Konfiguration wurde in die Datei gespeichert und gilt nach dem Start.",
            "Démon indisponible ; configuration enregistrée dans le fichier et appliquée après le démarrage.",
            "Daemon non disponibile; configurazione salvata nel file e applicata dopo l’avvio.",
            "Demonio no disponible; configuración guardada en el archivo y se aplicará al iniciar.",
            "데몬에 연결할 수 없습니다. 설정을 파일에 저장했으며 시작 후 적용됩니다.",
        ],
    ),
    (
        "Saved (daemon is not running; applies when started)",
        [
            "保存しました（デーモンは停止中。起動後に反映されます）",
            "Gespeichert (Daemon läuft nicht; gilt nach dem Start)",
            "Enregistré (le démon n’est pas en cours d’exécution ; s’applique au démarrage)",
            "Salvato (il daemon non è in esecuzione; si applica all’avvio)",
            "Guardado (el demonio no está en ejecución; se aplica al iniciar)",
            "저장됨(데몬이 실행 중이 아님, 시작 시 적용)",
        ],
    ),
    (
        "Control krdp-audio-relayd over a local Unix socket",
        [
            "ローカル Unix ソケット経由で krdp-audio-relayd を制御",
            "krdp-audio-relayd über einen lokalen Unix-Socket steuern",
            "Contrôler krdp-audio-relayd via un socket Unix local",
            "Controlla krdp-audio-relayd tramite un socket Unix locale",
            "Controla krdp-audio-relayd mediante un socket Unix local",
            "로컬 Unix 소켓으로 krdp-audio-relayd 제어",
        ],
    ),
    (
        "Tip: route audio to \"KRdp Audio Relay (Remote)\". Hover ? for setting help.",
        [
            "ヒント：転送する音声を仮想出力デバイス「KRdp Audio Relay (Remote)」へルーティングしてください。? にカーソルを合わせると説明が表示されます。",
            "Tipp: Audio an das virtuelle Ausgabegerät „KRdp Audio Relay (Remote)“ leiten. Für Hilfe zu einer Einstellung mit der Maus über ? fahren.",
            "Astuce : routez l’audio à transférer vers le périphérique de sortie virtuel « KRdp Audio Relay (Remote) ». Survolez ? pour l’aide d’un réglage.",
            "Suggerimento: instrada l’audio da inoltrare al dispositivo di output virtuale \"KRdp Audio Relay (Remote)\". Passa su ? per la guida di un’impostazione.",
            "Consejo: enruta el audio que quieras reenviar al dispositivo de salida virtual \"KRdp Audio Relay (Remote)\". Pasa el cursor por ? para ver la ayuda.",
            "팁: 전달할 오디오를 가상 출력 장치 \"KRdp Audio Relay (Remote)\"로 라우팅하세요. ? 위에 마우스를 올리면 설정 설명을 볼 수 있습니다.",
        ],
    ),
    (
        "Tip: plays on the default output. Close hides to tray; quit from the tray menu.",
        [
            "ヒント：既定の出力デバイスで再生します。閉じるとトレイに隠れ、終了はトレイメニューから行います。",
            "Tipp: Wiedergabe auf dem Standard-Ausgabegerät. Schließen blendet in den Infobereich aus; Beenden über das Menü.",
            "Astuce : lecture sur la sortie par défaut. Fermer masque dans la zone de notification ; quitter depuis son menu.",
            "Suggerimento: riproduzione sull’output predefinito. Chiudere nasconde nell’area di notifica; esci dal menu del vassoio.",
            "Consejo: se reproduce en la salida predeterminada. Cerrar oculta en la bandeja; salir desde su menú.",
            "팁: 기본 출력으로 재생합니다. 닫으면 트레이로 숨겨지고, 종료는 트레이 메뉴에서 합니다.",
        ],
    ),
    ("Capture source must not be empty", ["キャプチャ元を入力してください", "Aufnahmequelle darf nicht leer sein", "La source de capture ne doit pas être vide", "La sorgente di acquisizione non può essere vuota", "La fuente de captura no puede estar vacía", "캡처 소스를 비워 둘 수 없습니다"]),
    ("Listen address must not be empty", ["待ち受けアドレスを入力してください", "Listen-Adresse darf nicht leer sein", "L’adresse d’écoute ne doit pas être vide", "L’indirizzo di ascolto non può essere vuoto", "La dirección de escucha no puede estar vacía", "수신 주소를 비워 둘 수 없습니다"]),
    ("Invalid port (1-65535)", ["ポートが無効です（1-65535）", "Ungültiger Port (1–65535)", "Port invalide (1-65535)", "Porta non valida (1-65535)", "Puerto no válido (1-65535)", "잘못된 포트(1-65535)"]),
    ("Bitrate must be an integer", ["ビットレートは整数で入力してください", "Bitrate muss eine ganze Zahl sein", "Le débit doit être un entier", "Il bitrate deve essere un numero intero", "La tasa de bits debe ser un número entero", "비트레이트는 정수여야 합니다"]),
    ("Bitrate must be within", ["ビットレートの範囲：", "Bitrate muss liegen zwischen", "Le débit doit être compris entre", "Il bitrate deve essere compreso tra", "La tasa de bits debe estar entre", "비트레이트 범위:"]),
    ("Waiting for receiver", ["受信側の接続を待機中", "Warte auf Empfänger", "En attente du récepteur", "In attesa del ricevitore", "Esperando al receptor", "수신측 연결 대기 중"]),
    ("Connected", ["接続済み", "Verbunden", "Connecté", "Connesso", "Conectado", "연결됨"]),
    ("Disconnected", ["未接続", "Getrennt", "Déconnecté", "Disconnesso", "Desconectado", "연결 안 됨"]),
    ("Disconnected (retrying…)", ["未接続（再接続中…）", "Getrennt (erneuter Versuch…)", "Déconnecté (nouvelle tentative…)", "Disconnesso (nuovo tentativo…)", "Desconectado (reintentando…)", "연결 끊김(재시도 중…)"]),
    ("Latency", ["レイテンシ", "Latenz", "Latence", "Latenza", "Latencia", "지연 시간"]),
    ("Latency (receiver)", ["レイテンシ（受信側）", "Latenz (Empfänger)", "Latence (récepteur)", "Latenza (ricevitore)", "Latencia (receptor)", "지연 시간(수신측)"]),
    ("Sender address", ["送信側アドレス", "Sender-Adresse", "Adresse de l’émetteur", "Indirizzo del mittente", "Dirección del emisor", "송신측 주소"]),
    (
        "Address of the machine running krdp-audio-relayd. On Windows, enter the Linux machine's LAN IP (e.g. 192.168.1.100).",
        [
            "krdp-audio-relayd が動作するマシンのアドレス。Windows 側では Linux マシンの LAN IP（例：192.168.1.100）を入力します。",
            "Adresse des Rechners, auf dem krdp-audio-relayd läuft. Unter Windows die LAN-IP des Linux-Rechners eintragen (z. B. 192.168.1.100).",
            "Adresse de la machine exécutant krdp-audio-relayd. Sous Windows, saisissez l’IP LAN de la machine Linux (p. ex. 192.168.1.100).",
            "Indirizzo della macchina che esegue krdp-audio-relayd. Su Windows inserire l’IP LAN della macchina Linux (es. 192.168.1.100).",
            "Dirección de la máquina que ejecuta krdp-audio-relayd. En Windows, introduce la IP de la LAN de la máquina Linux (p. ej., 192.168.1.100).",
            "krdp-audio-relayd가 실행 중인 컴퓨터 주소입니다. Windows에서는 Linux 컴퓨터의 LAN IP(예: 192.168.1.100)를 입력하세요.",
        ],
    ),
    ("Port", ["ポート", "Port", "Port", "Porta", "Puerto", "포트"]),
    (
        "The sender's TCP listening port, default 47800.",
        [
            "送信側の TCP 待ち受けポート。既定値は 47800。",
            "TCP-Listen-Port des Senders, Standard 47800.",
            "Port d’écoute TCP de l’émetteur, 47800 par défaut.",
            "Porta TCP di ascolto del mittente, predefinita 47800.",
            "Puerto de escucha TCP del emisor, 47800 por defecto.",
            "송신측 TCP 수신 포트입니다. 기본값은 47800입니다.",
        ],
    ),
    ("Pre-buffer (ms)", ["プリバッファ (ms)", "Vorpuffer (ms)", "Pré-tampon (ms)", "Pre-buffer (ms)", "Prebúfer (ms)", "사전 버퍼(ms)"]),
    (
        "Pre-buffer before playback starts (10–500 ms, default 40). Larger absorbs more network jitter but adds latency; smaller lowers latency but risks underruns.",
        [
            "再生開始前に埋めるバッファ（10–500 ms、既定 40）。大きいほどジッターに強いが遅延が増え、小さいほど低遅延だがアンダーランしやすい。",
            "Vor dem Abspielen gefüllter Puffer (10–500 ms, Standard 40). Größer gleicht Netzwerk-Jitter besser aus, erhöht aber die Latenz; kleiner senkt die Latenz, birgt aber mehr Unterläufe.",
            "Tampon pré-rempli avant la lecture (10–500 ms, 40 par défaut). Plus grand absorbe mieux la gigue réseau mais ajoute de la latence ; plus petit réduit la latence mais risque des sous-alimentations.",
            "Buffer precaricato prima della riproduzione (10–500 ms, predefinito 40). Più grande assorbe meglio il jitter di rete ma aumenta la latenza; più piccolo riduce la latenza ma rischia underrun.",
            "Búfer precargado antes de reproducir (10–500 ms, 40 por defecto). Más grande absorbe mejor el jitter de red pero añade latencia; más pequeño reduce la latencia pero aumenta el riesgo de desbordamientos.",
            "재생 전에 미리 채우는 버퍼입니다(10–500ms, 기본 40). 클수록 네트워크 지터를 잘 흡수하지만 지연이 늘고, 작을수록 지연은 줄지만 언더런 위험이 커집니다.",
        ],
    ),
    ("Connect", ["接続", "Verbinden", "Connecter", "Connetti", "Conectar", "연결"]),
    ("Disconnect", ["切断", "Trennen", "Déconnecter", "Disconnetti", "Desconectar", "연결 해제"]),
    ("Please enter the sender address", ["送信側アドレスを入力してください", "Bitte Sender-Adresse eingeben", "Veuillez saisir l’adresse de l’émetteur", "Inserisci l’indirizzo del mittente", "Introduce la dirección del emisor", "송신측 주소를 입력하세요"]),
    ("Invalid pre-buffer (10-500 ms)", ["プリバッファが無効です（10-500 ms）", "Ungültiger Vorpuffer (10–500 ms)", "Pré-tampon invalide (10-500 ms)", "Pre-buffer non valido (10-500 ms)", "Prebúfer no válido (10-500 ms)", "잘못된 사전 버퍼(10-500ms)"]),
    (
        "Estimated latency from receive to playback: playout buffer + output device latency.",
        [
            "受信から再生までの推定レイテンシ：再生バッファ + 出力デバイスの遅延。",
            "Geschätzte Latenz von Empfang bis Wiedergabe: Wiedergabepuffer + Verzögerung des Ausgabegeräts.",
            "Latence estimée entre la réception et la lecture : tampon de lecture + latence du périphérique de sortie.",
            "Latenza stimata dalla ricezione alla riproduzione: buffer di riproduzione + latenza del dispositivo di output.",
            "Latencia estimada desde la recepción hasta la reproducción: búfer de reproducción + latencia del dispositivo de salida.",
            "수신에서 재생까지의 예상 지연 시간: 재생 버퍼 + 출력 장치 지연.",
        ],
    ),
    ("Receiver · plays remote audio locally", ["受信側 · リモートの音声をこの PC で再生", "Empfänger · spielt Remote-Audio lokal ab", "Récepteur · lit l’audio distant en local", "Ricevitore · riproduce localmente l’audio remoto", "Receptor · reproduce en local el audio remoto", "수신측 · 원격 오디오를 로컬에서 재생"]),
    ("Settings", ["設定", "Einstellungen", "Paramètres", "Impostazioni", "Configuración", "설정"]),
    ("Language", ["表示言語", "Sprache", "Langue", "Lingua", "Idioma", "언어"]),
    ("Autostart", ["自動起動", "Autostart", "Démarrage automatique", "Avvio automatico", "Inicio automático", "자동 시작"]),
    (
        "Choose the display language for the interface.",
        [
            "インターフェースの表示言語を選択します。変更はすぐに反映・保存されます。",
            "Anzeigesprache der Oberfläche wählen. Die Änderung wird sofort übernommen und gespeichert.",
            "Choisissez la langue d’affichage de l’interface. La modification s’applique et est enregistrée immédiatement.",
            "Scegli la lingua dell’interfaccia. La modifica si applica e viene salvata subito.",
            "Elige el idioma de la interfaz. El cambio se aplica y guarda de inmediato.",
            "인터페이스 표시 언어를 선택합니다. 변경 사항은 즉시 적용되고 저장됩니다.",
        ],
    ),
    (
        "Launch receiver at login",
        [
            "ログイン時に受信側を起動",
            "Empfänger bei Anmeldung starten",
            "Lancer le récepteur à la connexion",
            "Avvia il ricevitore all’accesso",
            "Iniciar el receptor al iniciar sesión",
            "로그인 시 수신측 시작",
        ],
    ),
    (
        "Launch the receiver GUI automatically when you sign in.",
        [
            "ログイン時に受信側 GUI を自動で起動します。",
            "Startet die Empfänger-GUI automatisch bei der Anmeldung.",
            "Lance automatiquement l’interface du récepteur à la connexion.",
            "Avvia automaticamente la GUI del ricevitore all’accesso.",
            "Inicia automáticamente la GUI del receptor al iniciar sesión.",
            "로그인 시 수신측 GUI를 자동으로 시작합니다.",
        ],
    ),
    (
        "Launch sender config at login",
        [
            "ログイン時に送信側設定を起動",
            "Sender-Konfiguration bei Anmeldung starten",
            "Lancer la configuration de l’émetteur à la connexion",
            "Avvia la configurazione del mittente all’accesso",
            "Iniciar la configuración del emisor al iniciar sesión",
            "로그인 시 송신측 설정 시작",
        ],
    ),
    (
        "Launch the sender configuration GUI automatically when you sign in.",
        [
            "ログイン時に送信側設定 GUI を自動で起動します。",
            "Startet die Sender-Konfigurations-GUI automatisch bei der Anmeldung.",
            "Lance automatiquement l’interface de configuration de l’émetteur à la connexion.",
            "Avvia automaticamente la GUI di configurazione del mittente all’accesso.",
            "Inicia automáticamente la GUI de configuración del emisor al iniciar sesión.",
            "로그인 시 송신측 설정 GUI를 자동으로 시작합니다.",
        ],
    ),
    (
        "Start sender daemon at login (systemd)",
        [
            "ログイン時に送信側デーモンを起動（systemd）",
            "Sender-Daemon bei Anmeldung starten (systemd)",
            "Démarrer le démon de l’émetteur à la connexion (systemd)",
            "Avvia il daemon del mittente all’accesso (systemd)",
            "Iniciar el demonio del emisor al iniciar sesión (systemd)",
            "로그인 시 송신측 데몬 시작 (systemd)",
        ],
    ),
    (
        "Enable the krdp-audio-relayd systemd user service so the sender daemon starts when you sign in.",
        [
            "krdp-audio-relayd の systemd ユーザーサービスを有効にし、ログイン時に送信側デーモンを自動起動します。",
            "Aktiviert den systemd-Benutzerdienst krdp-audio-relayd, damit der Sender-Daemon bei der Anmeldung startet.",
            "Active le service utilisateur systemd krdp-audio-relayd pour que le démon de l’émetteur démarre à la connexion.",
            "Abilita il servizio utente systemd krdp-audio-relayd così il daemon del mittente parte all’accesso.",
            "Activa el servicio de usuario systemd krdp-audio-relayd para que el demonio del emisor se inicie al iniciar sesión.",
            "krdp-audio-relayd systemd 사용자 서비스를 활성화하여 로그인 시 송신측 데몬을 자동으로 시작합니다.",
        ],
    ),
    ("On", ["オン", "An", "Activé", "Attivo", "Activado", "켜짐"]),
    ("Off", ["オフ", "Aus", "Désactivé", "Disattivo", "Desactivado", "꺼짐"]),
    (
        "Failed to update autostart",
        [
            "自動起動の更新に失敗しました",
            "Autostart konnte nicht aktualisiert werden",
            "Échec de la mise à jour du démarrage automatique",
            "Aggiornamento dell’avvio automatico non riuscito",
            "No se pudo actualizar el inicio automático",
            "자동 시작을 업데이트하지 못했습니다",
        ],
    ),

];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn language_order_and_names() {
        let codes: Vec<&str> = UI_LANGUAGES.iter().map(|(code, _)| *code).collect();
        assert_eq!(codes, vec!["zh", "en", "ja", "de", "fr", "it", "es", "ko"]);
        assert_eq!(ui_language_name("ja"), "日本語");
        assert_eq!(normalize_ui_language("DE"), Some("de"));
        assert_eq!(normalize_ui_language("xx"), None);
    }

    #[test]
    fn locale_detection() {
        assert_eq!(language_from_locale("zh_CN.UTF-8"), Some("zh"));
        assert_eq!(language_from_locale("ja-JP"), Some("ja"));
        assert_eq!(language_from_locale("de_DE@euro"), Some("de"));
        assert_eq!(language_from_locale("fr_FR.UTF-8"), Some("fr"));
        assert_eq!(language_from_locale("it_IT"), Some("it"));
        assert_eq!(language_from_locale("es_ES"), Some("es"));
        assert_eq!(language_from_locale("ko_KR.UTF-8"), Some("ko"));
        assert_eq!(language_from_locale("en_US.UTF-8"), Some("en"));
        assert_eq!(language_from_locale("C.UTF-8"), None);
        assert_eq!(language_from_locale("POSIX"), None);
    }

    #[test]
    fn translations_and_fallback() {
        assert_eq!(ui_text("zh", "关于", "About"), "关于");
        assert_eq!(ui_text("en", "关于", "About"), "About");
        assert_eq!(ui_text("ja", "关于", "About"), "概要");
        assert_eq!(ui_text("de", "关于", "About"), "Über");
        assert_eq!(ui_text("fr", "关于", "About"), "À propos");
        assert_eq!(ui_text("it", "关于", "About"), "Informazioni");
        assert_eq!(ui_text("es", "关于", "About"), "Acerca de");
        assert_eq!(ui_text("ko", "关于", "About"), "정보");
        assert_eq!(ui_text("ja", "关于", "Unknown key"), "Unknown key");
    }
}
