#!/usr/bin/env python3
"""Writes ../support.html: the support page in the landing page's languages
(the App Store's support address). Same scheme as gen_privacy.py: English in
the markup, the other languages put in place by the page (`?lang=de`, else the
language the app keeps, else the browser's)."""
import json
import pathlib

HERE = pathlib.Path(__file__).resolve().parent
LOCALES = HERE.parents[2] / "eulumdat-i18n" / "locales"
MAIL = '<a href="mailto:info@trahe.eu">info@trahe.eu</a>'
ISSUES = '<a href="https://github.com/holg/eulumdat-rs/issues">GitHub</a>'
REFUND = '<a href="https://reportaproblem.apple.com">reportaproblem.apple.com</a>'
VIDEOS = "https://www.youtube.com/@Candelabra-light"
SOURCE = "https://github.com/holg/eulumdat-rs"
FORMATS = "EULUMDAT (LDT), IES LM-63, IES TM-33 / ATLA, GLDF, L3D, TM-25, .spd / .spdx, DXF, PDF, SVG, IFC"


def restore(code):
    """The button's name as the app itself words it."""
    return json.loads((LOCALES / f"{code}.json").read_text(encoding="utf-8"))["ui"]["pro"]["restore"]


def more(videos, about, source):
    return f'<a href="{VIDEOS}">{videos}</a> · <a href="./">{about}</a> · <a href="{SOURCE}">{source}</a>'


def priv(text):
    return f'<a href="privacy.html">{text}</a>'


T = {
    "en": {
        "name": "English",
        "title": "Candelabra – support",
        "h1": "Candelabra support",
        "intro": "Help with the Candelabra apps for iPhone, iPad and Mac and with the web app at candelabra.eu.",
        "contact_h": "Contact",
        "contact_p": f"Write to {MAIL}. Bugs and wishes can also be reported in public on {ISSUES}. Please say which device and system you use and, if you can, attach the file that shows the problem.",
        "pro_h": "Candelabra Pro",
        "pro_free": "Every tool is free to open and use, and saving luminaire files (LDT, IES, TM-33) and diagrams is free. Candelabra Pro is a one-time purchase for saving and exporting from the designers, 3D views, editors and the digitizer, and for PDF reports. There is no subscription.",
        "pro_restore": "New device, or installed again? Open the Candelabra Pro screen in the app and choose “{restore}”, signed in with the Apple account you bought it with.",
        "pro_refund": f"Refunds are handled by Apple: {REFUND}.",
        "files_h": "Your files",
        "files_p": f"Candelabra opens {FORMATS} and pictures of plans and datasheets. They stay on your device; see the {priv('privacy policy')}.",
        "req_h": "Requirements",
        "req_p": "iPhone and iPad: iOS / iPadOS 17 or later. Mac: macOS 14 or later. Web app: a current browser; the 3D views need WebGPU.",
        "more_h": "Learn more",
        "more_p": more("Tutorial videos", "What Candelabra does", "Source code of the libraries"),
    },
    "de": {
        "name": "Deutsch",
        "title": "Candelabra – Support",
        "h1": "Support für Candelabra",
        "intro": "Hilfe zu den Candelabra-Apps für iPhone, iPad und Mac und zur Web-App auf candelabra.eu.",
        "contact_h": "Kontakt",
        "contact_p": f"Schreiben Sie an {MAIL}. Fehler und Wünsche können Sie auch öffentlich auf {ISSUES} melden. Bitte nennen Sie Gerät und System und hängen Sie, wenn möglich, die Datei an, die das Problem zeigt.",
        "pro_h": "Candelabra Pro",
        "pro_free": "Alle Werkzeuge lassen sich kostenlos öffnen und benutzen; das Speichern von Leuchtendateien (LDT, IES, TM-33) und Diagrammen ist ebenfalls kostenlos. Candelabra Pro ist ein einmaliger Kauf für das Speichern und Exportieren aus den Planern, 3D-Ansichten, Editoren und dem Digitalisierer sowie für PDF-Berichte. Es gibt kein Abonnement.",
        "pro_restore": "Neues Gerät oder neu installiert? Öffnen Sie in der App die Seite Candelabra Pro und wählen Sie „{restore}“, angemeldet mit dem Apple-Account, mit dem Sie gekauft haben.",
        "pro_refund": f"Erstattungen wickelt Apple ab: {REFUND}.",
        "files_h": "Ihre Dateien",
        "files_p": f"Candelabra öffnet {FORMATS} sowie Bilder von Plänen und Datenblättern. Sie bleiben auf Ihrem Gerät; siehe {priv('Datenschutzerklärung')}.",
        "req_h": "Voraussetzungen",
        "req_p": "iPhone und iPad: iOS / iPadOS 17 oder neuer. Mac: macOS 14 oder neuer. Web-App: ein aktueller Browser; die 3D-Ansichten brauchen WebGPU.",
        "more_h": "Mehr erfahren",
        "more_p": more("Videoanleitungen", "Was Candelabra kann", "Quellcode der Bibliotheken"),
    },
    "fr": {
        "name": "Français",
        "title": "Candelabra – assistance",
        "h1": "Assistance Candelabra",
        "intro": "Aide pour les apps Candelabra sur iPhone, iPad et Mac et pour l'application web sur candelabra.eu.",
        "contact_h": "Contact",
        "contact_p": f"Écrivez à {MAIL}. Les bogues et les souhaits peuvent aussi être signalés publiquement sur {ISSUES}. Indiquez votre appareil et votre système et joignez, si possible, le fichier qui montre le problème.",
        "pro_h": "Candelabra Pro",
        "pro_free": "Tous les outils s'ouvrent et s'utilisent gratuitement ; l'enregistrement des fichiers de luminaires (LDT, IES, TM-33) et des diagrammes est gratuit lui aussi. Candelabra Pro est un achat unique pour enregistrer et exporter depuis les concepteurs, les vues 3D, les éditeurs et le numériseur, et pour les rapports PDF. Il n'y a pas d'abonnement.",
        "pro_restore": "Nouvel appareil, ou app réinstallée ? Ouvrez l'écran Candelabra Pro dans l'app et choisissez « {restore} », connecté avec le compte Apple utilisé pour l'achat.",
        "pro_refund": f"Les remboursements sont gérés par Apple : {REFUND}.",
        "files_h": "Vos fichiers",
        "files_p": f"Candelabra ouvre {FORMATS} ainsi que des images de plans et de fiches techniques. Ils restent sur votre appareil ; voir la {priv('politique de confidentialité')}.",
        "req_h": "Configuration requise",
        "req_p": "iPhone et iPad : iOS / iPadOS 17 ou ultérieur. Mac : macOS 14 ou ultérieur. Application web : un navigateur récent ; les vues 3D demandent WebGPU.",
        "more_h": "En savoir plus",
        "more_p": more("Tutoriels vidéo", "Ce que fait Candelabra", "Code source des bibliothèques"),
    },
    "es": {
        "name": "Español",
        "title": "Candelabra – soporte",
        "h1": "Soporte de Candelabra",
        "intro": "Ayuda con las apps de Candelabra para iPhone, iPad y Mac y con la aplicación web en candelabra.eu.",
        "contact_h": "Contacto",
        "contact_p": f"Escribe a {MAIL}. Los errores y las sugerencias también se pueden comunicar en público en {ISSUES}. Indica tu dispositivo y tu sistema y, si puedes, adjunta el archivo que muestra el problema.",
        "pro_h": "Candelabra Pro",
        "pro_free": "Todas las herramientas se abren y se usan gratis, y guardar archivos de luminarias (LDT, IES, TM-33) y diagramas también es gratis. Candelabra Pro es una compra única para guardar y exportar desde los diseñadores, las vistas 3D, los editores y el digitalizador, y para los informes PDF. No hay suscripción.",
        "pro_restore": "¿Dispositivo nuevo, o app reinstalada? Abre la pantalla Candelabra Pro en la app y elige «{restore}», con la cuenta de Apple con la que compraste.",
        "pro_refund": f"Los reembolsos los gestiona Apple: {REFUND}.",
        "files_h": "Tus archivos",
        "files_p": f"Candelabra abre {FORMATS} e imágenes de planos y hojas de datos. Se quedan en tu dispositivo; consulta la {priv('política de privacidad')}.",
        "req_h": "Requisitos",
        "req_p": "iPhone y iPad: iOS / iPadOS 17 o posterior. Mac: macOS 14 o posterior. Aplicación web: un navegador actual; las vistas 3D necesitan WebGPU.",
        "more_h": "Más información",
        "more_p": more("Vídeos tutoriales", "Qué hace Candelabra", "Código fuente de las bibliotecas"),
    },
    "it": {
        "name": "Italiano",
        "title": "Candelabra – supporto",
        "h1": "Supporto Candelabra",
        "intro": "Aiuto per le app Candelabra per iPhone, iPad e Mac e per l'applicazione web su candelabra.eu.",
        "contact_h": "Contatto",
        "contact_p": f"Scrivi a {MAIL}. Errori e richieste si possono segnalare anche pubblicamente su {ISSUES}. Indica dispositivo e sistema e, se puoi, allega il file che mostra il problema.",
        "pro_h": "Candelabra Pro",
        "pro_free": "Tutti gli strumenti si aprono e si usano gratis, e anche il salvataggio dei file degli apparecchi (LDT, IES, TM-33) e dei diagrammi è gratuito. Candelabra Pro è un acquisto unico per salvare ed esportare dai progetti, dalle viste 3D, dagli editor e dal digitalizzatore, e per i report PDF. Non c'è abbonamento.",
        "pro_restore": "Nuovo dispositivo, o app reinstallata? Apri la schermata Candelabra Pro nell'app e scegli «{restore}», con l'account Apple usato per l'acquisto.",
        "pro_refund": f"I rimborsi sono gestiti da Apple: {REFUND}.",
        "files_h": "I tuoi file",
        "files_p": f"Candelabra apre {FORMATS} e immagini di planimetrie e schede tecniche. Restano sul tuo dispositivo; vedi l'{priv('informativa sulla privacy')}.",
        "req_h": "Requisiti",
        "req_p": "iPhone e iPad: iOS / iPadOS 17 o successivo. Mac: macOS 14 o successivo. Applicazione web: un browser aggiornato; le viste 3D richiedono WebGPU.",
        "more_h": "Per saperne di più",
        "more_p": more("Video tutorial", "Che cosa fa Candelabra", "Codice sorgente delle librerie"),
    },
    "ru": {
        "name": "Русский",
        "title": "Candelabra – поддержка",
        "h1": "Поддержка Candelabra",
        "intro": "Помощь по приложениям Candelabra для iPhone, iPad и Mac и по веб-приложению на candelabra.eu.",
        "contact_h": "Контакт",
        "contact_p": f"Пишите на {MAIL}. Об ошибках и пожеланиях можно также сообщить открыто на {ISSUES}. Укажите устройство и систему и, если можно, приложите файл, на котором видна проблема.",
        "pro_h": "Candelabra Pro",
        "pro_free": "Все инструменты открываются и работают бесплатно; сохранение файлов светильников (LDT, IES, TM-33) и диаграмм тоже бесплатно. Candelabra Pro — разовая покупка для сохранения и экспорта из проектировщиков, 3D-видов, редакторов и оцифровщика, а также для PDF-отчётов. Подписки нет.",
        "pro_restore": "Новое устройство или приложение установлено заново? Откройте в приложении экран Candelabra Pro и выберите «{restore}», войдя с той учётной записью Apple, с которой была сделана покупка.",
        "pro_refund": f"Возвратами занимается Apple: {REFUND}.",
        "files_h": "Ваши файлы",
        "files_p": f"Candelabra открывает {FORMATS}, а также изображения планов и технических описаний. Они остаются на вашем устройстве; см. {priv('политику конфиденциальности')}.",
        "req_h": "Требования",
        "req_p": "iPhone и iPad: iOS / iPadOS 17 или новее. Mac: macOS 14 или новее. Веб-приложение: современный браузер; для 3D-видов нужен WebGPU.",
        "more_h": "Подробнее",
        "more_p": more("Видеоуроки", "Что умеет Candelabra", "Исходный код библиотек"),
    },
    "pt-BR": {
        "name": "Português (Brasil)",
        "title": "Candelabra – suporte",
        "h1": "Suporte do Candelabra",
        "intro": "Ajuda com os apps do Candelabra para iPhone, iPad e Mac e com o aplicativo web em candelabra.eu.",
        "contact_h": "Contato",
        "contact_p": f"Escreva para {MAIL}. Erros e sugestões também podem ser relatados publicamente no {ISSUES}. Diga qual dispositivo e sistema você usa e, se puder, anexe o arquivo que mostra o problema.",
        "pro_h": "Candelabra Pro",
        "pro_free": "Todas as ferramentas abrem e funcionam de graça, e salvar arquivos de luminárias (LDT, IES, TM-33) e diagramas também é gratuito. O Candelabra Pro é uma compra única para salvar e exportar a partir dos projetos, das vistas 3D, dos editores e do digitalizador, e para os relatórios em PDF. Não há assinatura.",
        "pro_restore": "Dispositivo novo, ou app reinstalado? Abra a tela Candelabra Pro no app e escolha “{restore}”, com a conta Apple usada na compra.",
        "pro_refund": f"Os reembolsos são tratados pela Apple: {REFUND}.",
        "files_h": "Seus arquivos",
        "files_p": f"O Candelabra abre {FORMATS} e imagens de plantas e folhas de dados. Eles ficam no seu dispositivo; veja a {priv('política de privacidade')}.",
        "req_h": "Requisitos",
        "req_p": "iPhone e iPad: iOS / iPadOS 17 ou posterior. Mac: macOS 14 ou posterior. Aplicativo web: um navegador atual; as vistas 3D precisam de WebGPU.",
        "more_h": "Saiba mais",
        "more_p": more("Vídeos tutoriais", "O que o Candelabra faz", "Código-fonte das bibliotecas"),
    },
    "zh": {
        "name": "中文",
        "title": "Candelabra – 支持",
        "h1": "Candelabra 支持",
        "intro": "关于 iPhone、iPad 和 Mac 上的 Candelabra 应用，以及 candelabra.eu 上的网页应用的帮助。",
        "contact_h": "联系方式",
        "contact_p": f"请写信至 {MAIL}。错误和建议也可以在 {ISSUES} 上公开提交。请说明你使用的设备和系统，并尽可能附上能重现问题的文件。",
        "pro_h": "Candelabra Pro",
        "pro_free": "所有工具都可以免费打开和使用，保存灯具文件（LDT、IES、TM-33）和图表同样免费。Candelabra Pro 是一次性购买，用于从各设计器、三维视图、编辑器和数字化工具中保存和导出，以及生成 PDF 报告。没有订阅。",
        "pro_restore": "换了新设备，或重新安装了应用？在应用中打开 Candelabra Pro 页面，选择“{restore}”，并使用购买时的 Apple 账户登录。",
        "pro_refund": f"退款由 Apple 处理：{REFUND}。",
        "files_h": "你的文件",
        "files_p": f"Candelabra 可以打开 {FORMATS}，以及平面图和数据手册的图片。它们留在你的设备上；参见{priv('隐私政策')}。",
        "req_h": "系统要求",
        "req_p": "iPhone 和 iPad：iOS / iPadOS 17 或更高版本。Mac：macOS 14 或更高版本。网页应用：较新的浏览器；三维视图需要 WebGPU。",
        "more_h": "了解更多",
        "more_p": more("视频教程", "Candelabra 能做什么", "库的源代码"),
    },
}

en = T["en"]
for code, texts in T.items():
    assert not set(en) - set(texts), f"{code}: missing {sorted(set(en) - set(texts))}"
    texts["pro_restore"] = texts["pro_restore"].format(restore=restore(code))

ORDER = [("h1", "h1", ""), ("intro", "p", "muted"), ("contact_h", "h2", ""), ("contact_p", "p", ""),
         ("pro_h", "h2", ""), ("pro_free", "p", ""), ("pro_restore", "p", ""), ("pro_refund", "p", ""),
         ("files_h", "h2", ""), ("files_p", "p", ""), ("req_h", "h2", ""), ("req_p", "p", ""),
         ("more_h", "h2", ""), ("more_p", "p", "")]
body = "\n".join(
    f'<{tag}{(" class=" + chr(34) + cls + chr(34)) if cls else ""} data-t="{key}">{en[key]}</{tag}>'
    for key, tag, cls in ORDER
)
options = "".join(f'<option value="{c}">{v["name"]}</option>' for c, v in T.items())
data = json.dumps({c: {k: v for k, v in x.items() if k != "name"} for c, x in T.items() if c != "en"},
                  ensure_ascii=False, separators=(",", ":"))

page = f"""<!doctype html>
<html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1">
<title>{en["title"]}</title>
<style>
 body {{ font: 16px/1.55 system-ui, sans-serif; max-width: 760px; margin: 32px auto; padding: 0 18px; color: #1d2330; }}
 h1 {{ font-size: 1.6rem; }} h2 {{ font-size: 1.15rem; margin-top: 1.8em; }}
 a {{ color: #1a5fb4; }} .muted {{ color: #5c6575; }}
 .top {{ display: flex; justify-content: space-between; align-items: center; }}
</style></head><body>
<p class="muted top"><a href="./">← Candelabra</a> <select id="lang" aria-label="Language">{options}</select></p>
{body}
<script>
const T = {data};
const EN = {{}};
document.querySelectorAll("[data-t]").forEach(e => EN[e.dataset.t] = e.innerHTML);
EN.title = document.title;
function pick(code) {{
  if (!code) return null;
  if (code === "en" || T[code]) return code;
  const short = code.toLowerCase().split("-")[0];
  if (short === "pt") return "pt-BR";
  return short === "en" || T[short] ? short : null;
}}
function show(code) {{
  const texts = T[code] || EN;
  document.querySelectorAll("[data-t]").forEach(e => e.innerHTML = texts[e.dataset.t] || EN[e.dataset.t]);
  document.title = texts.title || EN.title;
  document.documentElement.lang = code;
  document.getElementById("lang").value = code;
}}
let kept = null;
try {{ kept = localStorage.getItem("eulumdat_language"); }} catch (e) {{}}
const asked = new URLSearchParams(location.search).get("lang");
show(pick(asked) || pick(kept) || pick(navigator.language) || "en");
document.getElementById("lang").addEventListener("change", e => {{
  show(e.target.value);
  try {{ localStorage.setItem("eulumdat_language", e.target.value); }} catch (err) {{}}
}});
</script>
</body></html>
"""
out = HERE.parent / "support.html"
out.write_text(page, encoding="utf-8")
print(f"wrote {out} ({len(page)} characters, {len(T)} languages)")
