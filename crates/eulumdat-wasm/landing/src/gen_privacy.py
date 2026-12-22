#!/usr/bin/env python3
"""Writes ../privacy.html: the privacy policy in the landing page's languages.

English is in the markup (readers without scripts get it); the page puts the
chosen language's texts in place: `?lang=zh`, else the language the app and
the landing page keep (`eulumdat_language`), else the browser's.
"""
import json
import pathlib

OSM = '<a href="https://wiki.osmfoundation.org/wiki/Privacy_Policy">{}</a>'
APPLE = '<a href="https://www.apple.com/legal/privacy/">{}</a>'
GOOGLE = '<a href="https://policies.google.com/privacy">{}</a>'

T = {
    "en": {
        "name": "English",
        "title": "Candelabra – privacy policy",
        "h1": "Candelabra privacy policy",
        "updated": "Last updated: December 2026. Candelabra was called Eulumdat before version 2; this policy covers the apps for iPhone, iPad, Mac and Android and the web app at candelabra.eu.",
        "short_h": "In short",
        "s1": "Your files stay on your device. Candelabra has no account, no analytics, no advertising and no tracking.",
        "s2": "We run no server that receives your luminaires, projects, plans or pictures.",
        "s3": "Some views fetch map or satellite pictures from other providers. That happens only when you open those views.",
        "dev_h": "What stays on your device",
        "dev_p1": "Photometric files (LDT, IES, TM-33, GLDF, ray files), spectra, floor plans, datasheets, pictures, projects and settings are read and kept on your device: in the app's own storage on iPhone, iPad and Mac, and in your browser's storage for the web app. Calculations, reports and the reading of text in pictures run on your device. Nothing of this is uploaded to us or to anyone else.",
        "dev_p2": "Deleting the app, or clearing the site's data in your browser, removes it.",
        "net_h": "When Candelabra uses the internet",
        "net_p": "These views ask other providers for pictures. As with any request on the internet, the provider sees your IP address and which part of the map you asked for. Candelabra sends them nothing else, and no file of yours.",
        "th1": "View", "th2": "What is fetched", "th3": "From",
        "r1a": "Site map under the Outdoor designer",
        "r1b": "Map tiles of the area shown",
        "r1c": "OpenStreetMap (" + OSM.format("privacy policy") + "), and for the other map styles OpenStreetMap France and OpenTopoMap",
        "r2a": "Globe (choosing a place)",
        "r2b": "Satellite pictures or map tiles of the area shown, when a detail layer is on",
        "r2c": "NASA GIBS / Earthdata, OpenStreetMap",
        "r3a": "Links to other sites", "r3b": "Opened in your browser", "r3c": "The site you chose",
        "net_core": "The core of the app (opening files, diagrams, designers, reports) works without an internet connection.",
        "buy_h": "Purchases",
        "buy_p": "Candelabra Pro is bought through Apple's App Store or through Google Play, depending on your device. Apple or Google handles the payment; we receive no name, address or payment details. See " + APPLE.format("Apple's privacy policy") + " and " + GOOGLE.format("Google's privacy policy") + ".",
        "web_h": "The web site",
        "web_p": "candelabra.eu sets no cookies for tracking and loads no analytics or advertising scripts. The web app keeps your projects and settings in your browser (local storage and IndexedDB). Like every web server, ours receives your IP address and the address of the page you ask for in order to deliver it.",
        "kids_h": "Children",
        "kids_p": "Candelabra is a tool for lighting professionals and students. It collects no data from anyone, children included.",
        "chg_h": "Changes",
        "chg_p": "If this policy changes, the new text is published here with its date.",
        "contact_h": "Contact",
    },
    "de": {
        "name": "Deutsch",
        "title": "Candelabra – Datenschutzerklärung",
        "h1": "Datenschutzerklärung von Candelabra",
        "updated": "Stand: Dezember 2026. Candelabra hieß vor Version 2 Eulumdat; diese Erklärung gilt für die Apps für iPhone, iPad, Mac und Android und für die Web-App auf candelabra.eu.",
        "short_h": "Kurz gesagt",
        "s1": "Ihre Dateien bleiben auf Ihrem Gerät. Candelabra hat kein Benutzerkonto, keine Analyse, keine Werbung und kein Tracking.",
        "s2": "Wir betreiben keinen Server, der Ihre Leuchten, Projekte, Pläne oder Bilder erhält.",
        "s3": "Einige Ansichten laden Karten- oder Satellitenbilder von anderen Anbietern. Das geschieht nur, wenn Sie diese Ansichten öffnen.",
        "dev_h": "Was auf Ihrem Gerät bleibt",
        "dev_p1": "Photometrische Dateien (LDT, IES, TM-33, GLDF, Strahlendateien), Spektren, Grundrisse, Datenblätter, Bilder, Projekte und Einstellungen werden auf Ihrem Gerät gelesen und gespeichert: im eigenen Speicher der App auf iPhone, iPad und Mac und im Speicher Ihres Browsers bei der Web-App. Berechnungen, Berichte und die Texterkennung in Bildern laufen auf Ihrem Gerät. Nichts davon wird an uns oder an Dritte hochgeladen.",
        "dev_p2": "Wenn Sie die App löschen oder die Daten der Website in Ihrem Browser löschen, sind sie entfernt.",
        "net_h": "Wann Candelabra das Internet nutzt",
        "net_p": "Diese Ansichten fragen Bilder bei anderen Anbietern an. Wie bei jeder Anfrage im Internet sieht der Anbieter Ihre IP-Adresse und den angefragten Kartenausschnitt. Candelabra sendet ihnen sonst nichts und keine Ihrer Dateien.",
        "th1": "Ansicht", "th2": "Was geladen wird", "th3": "Von",
        "r1a": "Lageplan unter dem Außenplaner",
        "r1b": "Kartenkacheln des gezeigten Gebiets",
        "r1c": "OpenStreetMap (" + OSM.format("Datenschutzerklärung") + "), für die anderen Kartenstile OpenStreetMap France und OpenTopoMap",
        "r2a": "Globus (Ortswahl)",
        "r2b": "Satellitenbilder oder Kartenkacheln des gezeigten Gebiets, wenn eine Detailebene eingeschaltet ist",
        "r2c": "NASA GIBS / Earthdata, OpenStreetMap",
        "r3a": "Links zu anderen Websites", "r3b": "Werden in Ihrem Browser geöffnet", "r3c": "Die gewählte Website",
        "net_core": "Der Kern der App (Dateien öffnen, Diagramme, Planer, Berichte) arbeitet ohne Internetverbindung.",
        "buy_h": "Käufe",
        "buy_p": "Candelabra Pro wird je nach Gerät über den App Store von Apple oder über Google Play gekauft. Apple bzw. Google wickelt die Zahlung ab; wir erhalten weder Namen noch Adresse noch Zahlungsdaten. Siehe " + APPLE.format("Datenschutzerklärung von Apple") + " und " + GOOGLE.format("Datenschutzerklärung von Google") + ".",
        "web_h": "Die Website",
        "web_p": "candelabra.eu setzt keine Tracking-Cookies und lädt keine Analyse- oder Werbeskripte. Die Web-App speichert Ihre Projekte und Einstellungen in Ihrem Browser (Local Storage und IndexedDB). Wie jeder Webserver erhält unserer Ihre IP-Adresse und die Adresse der angefragten Seite, um sie auszuliefern.",
        "kids_h": "Kinder",
        "kids_p": "Candelabra ist ein Werkzeug für Lichtplaner und Studierende. Es erhebt von niemandem Daten, auch nicht von Kindern.",
        "chg_h": "Änderungen",
        "chg_p": "Wenn sich diese Erklärung ändert, wird der neue Text hier mit Datum veröffentlicht.",
        "contact_h": "Kontakt",
    },
    "fr": {
        "name": "Français",
        "title": "Candelabra – politique de confidentialité",
        "h1": "Politique de confidentialité de Candelabra",
        "updated": "Dernière mise à jour : décembre 2026. Candelabra s'appelait Eulumdat avant la version 2 ; cette politique couvre les apps pour iPhone, iPad, Mac et Android et l'application web sur candelabra.eu.",
        "short_h": "En bref",
        "s1": "Vos fichiers restent sur votre appareil. Candelabra n'a ni compte, ni mesure d'audience, ni publicité, ni suivi.",
        "s2": "Nous n'exploitons aucun serveur qui reçoit vos luminaires, projets, plans ou images.",
        "s3": "Certaines vues chargent des images de carte ou de satellite auprès d'autres fournisseurs. Cela n'arrive que lorsque vous ouvrez ces vues.",
        "dev_h": "Ce qui reste sur votre appareil",
        "dev_p1": "Les fichiers photométriques (LDT, IES, TM-33, GLDF, fichiers de rayons), les spectres, les plans, les fiches techniques, les images, les projets et les réglages sont lus et conservés sur votre appareil : dans le stockage propre de l'app sur iPhone, iPad et Mac, et dans le stockage de votre navigateur pour l'application web. Les calculs, les rapports et la lecture du texte dans les images s'exécutent sur votre appareil. Rien de tout cela n'est envoyé, ni à nous ni à qui que ce soit.",
        "dev_p2": "Supprimer l'app, ou effacer les données du site dans votre navigateur, les supprime.",
        "net_h": "Quand Candelabra utilise Internet",
        "net_p": "Ces vues demandent des images à d'autres fournisseurs. Comme pour toute requête sur Internet, le fournisseur voit votre adresse IP et la partie de la carte demandée. Candelabra ne leur envoie rien d'autre, et aucun de vos fichiers.",
        "th1": "Vue", "th2": "Ce qui est chargé", "th3": "Auprès de",
        "r1a": "Plan de situation sous le concepteur extérieur",
        "r1b": "Tuiles de carte de la zone affichée",
        "r1c": "OpenStreetMap (" + OSM.format("politique de confidentialité") + "), et pour les autres styles de carte OpenStreetMap France et OpenTopoMap",
        "r2a": "Globe (choix d'un lieu)",
        "r2b": "Images satellite ou tuiles de carte de la zone affichée, quand une couche de détail est activée",
        "r2c": "NASA GIBS / Earthdata, OpenStreetMap",
        "r3a": "Liens vers d'autres sites", "r3b": "Ouverts dans votre navigateur", "r3c": "Le site choisi",
        "net_core": "Le cœur de l'app (ouverture des fichiers, diagrammes, concepteurs, rapports) fonctionne sans connexion Internet.",
        "buy_h": "Achats",
        "buy_p": "Candelabra Pro s'achète sur l'App Store d'Apple ou sur Google Play, selon votre appareil. Apple ou Google gère le paiement ; nous ne recevons ni nom, ni adresse, ni données de paiement. Voir " + APPLE.format("la politique de confidentialité d'Apple") + " et " + GOOGLE.format("celle de Google") + ".",
        "web_h": "Le site web",
        "web_p": "candelabra.eu ne dépose aucun cookie de suivi et ne charge aucun script de mesure d'audience ou de publicité. L'application web conserve vos projets et réglages dans votre navigateur (stockage local et IndexedDB). Comme tout serveur web, le nôtre reçoit votre adresse IP et l'adresse de la page demandée afin de la fournir.",
        "kids_h": "Enfants",
        "kids_p": "Candelabra est un outil pour les professionnels et les étudiants de l'éclairage. Il ne collecte de données auprès de personne, enfants compris.",
        "chg_h": "Modifications",
        "chg_p": "Si cette politique change, le nouveau texte est publié ici avec sa date.",
        "contact_h": "Contact",
    },
    "es": {
        "name": "Español",
        "title": "Candelabra – política de privacidad",
        "h1": "Política de privacidad de Candelabra",
        "updated": "Última actualización: diciembre de 2026. Candelabra se llamaba Eulumdat antes de la versión 2; esta política cubre las apps para iPhone, iPad, Mac y Android y la aplicación web en candelabra.eu.",
        "short_h": "En resumen",
        "s1": "Tus archivos se quedan en tu dispositivo. Candelabra no tiene cuenta, ni analíticas, ni publicidad, ni seguimiento.",
        "s2": "No tenemos ningún servidor que reciba tus luminarias, proyectos, planos o imágenes.",
        "s3": "Algunas vistas cargan imágenes de mapa o de satélite de otros proveedores. Eso ocurre solo cuando abres esas vistas.",
        "dev_h": "Lo que se queda en tu dispositivo",
        "dev_p1": "Los archivos fotométricos (LDT, IES, TM-33, GLDF, archivos de rayos), los espectros, los planos, las hojas de datos, las imágenes, los proyectos y los ajustes se leen y se guardan en tu dispositivo: en el almacenamiento propio de la app en iPhone, iPad y Mac, y en el almacenamiento de tu navegador en la aplicación web. Los cálculos, los informes y la lectura de texto en imágenes se ejecutan en tu dispositivo. Nada de esto se sube, ni a nosotros ni a nadie.",
        "dev_p2": "Al eliminar la app, o al borrar los datos del sitio en tu navegador, desaparecen.",
        "net_h": "Cuándo usa Candelabra Internet",
        "net_p": "Estas vistas piden imágenes a otros proveedores. Como en cualquier petición en Internet, el proveedor ve tu dirección IP y la parte del mapa que pediste. Candelabra no les envía nada más, ni ningún archivo tuyo.",
        "th1": "Vista", "th2": "Qué se carga", "th3": "De",
        "r1a": "Mapa del emplazamiento bajo el diseñador de exteriores",
        "r1b": "Teselas de mapa de la zona mostrada",
        "r1c": "OpenStreetMap (" + OSM.format("política de privacidad") + "), y para los otros estilos de mapa OpenStreetMap France y OpenTopoMap",
        "r2a": "Globo (elegir un lugar)",
        "r2b": "Imágenes de satélite o teselas de mapa de la zona mostrada, cuando una capa de detalle está activada",
        "r2c": "NASA GIBS / Earthdata, OpenStreetMap",
        "r3a": "Enlaces a otros sitios", "r3b": "Se abren en tu navegador", "r3c": "El sitio que elegiste",
        "net_core": "El núcleo de la app (abrir archivos, diagramas, diseñadores, informes) funciona sin conexión a Internet.",
        "buy_h": "Compras",
        "buy_p": "Candelabra Pro se compra en el App Store de Apple o en Google Play, según tu dispositivo. Apple o Google gestiona el pago; no recibimos nombre, dirección ni datos de pago. Consulta " + APPLE.format("la política de privacidad de Apple") + " y " + GOOGLE.format("la de Google") + ".",
        "web_h": "El sitio web",
        "web_p": "candelabra.eu no usa cookies de seguimiento ni carga scripts de analíticas o publicidad. La aplicación web guarda tus proyectos y ajustes en tu navegador (almacenamiento local e IndexedDB). Como todo servidor web, el nuestro recibe tu dirección IP y la dirección de la página que pides para poder entregarla.",
        "kids_h": "Menores",
        "kids_p": "Candelabra es una herramienta para profesionales y estudiantes de la iluminación. No recoge datos de nadie, tampoco de menores.",
        "chg_h": "Cambios",
        "chg_p": "Si esta política cambia, el nuevo texto se publica aquí con su fecha.",
        "contact_h": "Contacto",
    },
    "it": {
        "name": "Italiano",
        "title": "Candelabra – informativa sulla privacy",
        "h1": "Informativa sulla privacy di Candelabra",
        "updated": "Ultimo aggiornamento: dicembre 2026. Prima della versione 2 Candelabra si chiamava Eulumdat; questa informativa riguarda le app per iPhone, iPad, Mac e Android e l'applicazione web su candelabra.eu.",
        "short_h": "In breve",
        "s1": "I tuoi file restano sul tuo dispositivo. Candelabra non ha account, né statistiche, né pubblicità, né tracciamento.",
        "s2": "Non gestiamo alcun server che riceva i tuoi apparecchi, progetti, planimetrie o immagini.",
        "s3": "Alcune viste caricano immagini di mappa o satellitari da altri fornitori. Succede solo quando apri quelle viste.",
        "dev_h": "Che cosa resta sul tuo dispositivo",
        "dev_p1": "I file fotometrici (LDT, IES, TM-33, GLDF, file di raggi), gli spettri, le planimetrie, le schede tecniche, le immagini, i progetti e le impostazioni vengono letti e conservati sul tuo dispositivo: nello spazio dell'app su iPhone, iPad e Mac, e nello spazio del tuo browser per l'applicazione web. I calcoli, i report e la lettura del testo nelle immagini avvengono sul tuo dispositivo. Nulla di tutto questo viene caricato, né a noi né ad altri.",
        "dev_p2": "Eliminando l'app, o cancellando i dati del sito nel browser, vengono rimossi.",
        "net_h": "Quando Candelabra usa Internet",
        "net_p": "Queste viste chiedono immagini ad altri fornitori. Come per ogni richiesta su Internet, il fornitore vede il tuo indirizzo IP e la parte di mappa richiesta. Candelabra non invia loro nient'altro, e nessun tuo file.",
        "th1": "Vista", "th2": "Che cosa viene caricato", "th3": "Da",
        "r1a": "Mappa del sito sotto il progetto esterni",
        "r1b": "Tasselli di mappa dell'area mostrata",
        "r1c": "OpenStreetMap (" + OSM.format("informativa sulla privacy") + "), e per gli altri stili di mappa OpenStreetMap France e OpenTopoMap",
        "r2a": "Globo (scelta di un luogo)",
        "r2b": "Immagini satellitari o tasselli di mappa dell'area mostrata, quando un livello di dettaglio è attivo",
        "r2c": "NASA GIBS / Earthdata, OpenStreetMap",
        "r3a": "Link ad altri siti", "r3b": "Aperti nel tuo browser", "r3c": "Il sito scelto",
        "net_core": "Il nucleo dell'app (apertura dei file, diagrammi, progettazione, report) funziona senza connessione a Internet.",
        "buy_h": "Acquisti",
        "buy_p": "Candelabra Pro si acquista sull'App Store di Apple o su Google Play, a seconda del dispositivo. Apple o Google gestisce il pagamento; noi non riceviamo nome, indirizzo o dati di pagamento. Vedi " + APPLE.format("l'informativa sulla privacy di Apple") + " e " + GOOGLE.format("quella di Google") + ".",
        "web_h": "Il sito web",
        "web_p": "candelabra.eu non imposta cookie di tracciamento e non carica script di statistiche o pubblicità. L'applicazione web conserva progetti e impostazioni nel tuo browser (local storage e IndexedDB). Come ogni server web, il nostro riceve il tuo indirizzo IP e l'indirizzo della pagina richiesta per poterla fornire.",
        "kids_h": "Minori",
        "kids_p": "Candelabra è uno strumento per professionisti e studenti dell'illuminazione. Non raccoglie dati da nessuno, minori compresi.",
        "chg_h": "Modifiche",
        "chg_p": "Se questa informativa cambia, il nuovo testo viene pubblicato qui con la data.",
        "contact_h": "Contatto",
    },
    "ru": {
        "name": "Русский",
        "title": "Candelabra – политика конфиденциальности",
        "h1": "Политика конфиденциальности Candelabra",
        "updated": "Последнее обновление: декабрь 2026 г. До версии 2 Candelabra называлась Eulumdat; эта политика относится к приложениям для iPhone, iPad, Mac и Android и к веб-приложению на candelabra.eu.",
        "short_h": "Коротко",
        "s1": "Ваши файлы остаются на вашем устройстве. В Candelabra нет учётной записи, аналитики, рекламы и отслеживания.",
        "s2": "У нас нет сервера, который получал бы ваши светильники, проекты, планы или изображения.",
        "s3": "Некоторые виды загружают изображения карт или спутниковые снимки у других поставщиков. Это происходит только тогда, когда вы открываете эти виды.",
        "dev_h": "Что остаётся на вашем устройстве",
        "dev_p1": "Фотометрические файлы (LDT, IES, TM-33, GLDF, файлы лучей), спектры, планы этажей, технические описания, изображения, проекты и настройки читаются и хранятся на вашем устройстве: в собственном хранилище приложения на iPhone, iPad и Mac и в хранилище вашего браузера для веб-приложения. Расчёты, отчёты и распознавание текста на изображениях выполняются на вашем устройстве. Ничто из этого не передаётся ни нам, ни кому-либо ещё.",
        "dev_p2": "Удаление приложения или очистка данных сайта в браузере удаляет их.",
        "net_h": "Когда Candelabra использует интернет",
        "net_p": "Эти виды запрашивают изображения у других поставщиков. Как при любом запросе в интернете, поставщик видит ваш IP-адрес и запрошенный участок карты. Больше Candelabra ничего им не отправляет, и ни одного вашего файла.",
        "th1": "Вид", "th2": "Что загружается", "th3": "Откуда",
        "r1a": "Карта участка под наружным проектом",
        "r1b": "Тайлы карты показанного участка",
        "r1c": "OpenStreetMap (" + OSM.format("политика конфиденциальности") + "), для других стилей карты — OpenStreetMap France и OpenTopoMap",
        "r2a": "Глобус (выбор места)",
        "r2b": "Спутниковые снимки или тайлы карты показанного участка, когда включён слой детализации",
        "r2c": "NASA GIBS / Earthdata, OpenStreetMap",
        "r3a": "Ссылки на другие сайты", "r3b": "Открываются в вашем браузере", "r3c": "Выбранный вами сайт",
        "net_core": "Основа приложения (открытие файлов, диаграммы, проектирование, отчёты) работает без подключения к интернету.",
        "buy_h": "Покупки",
        "buy_p": "Candelabra Pro покупается в App Store компании Apple или в Google Play, в зависимости от устройства. Платёж обрабатывает Apple или Google; мы не получаем ни имени, ни адреса, ни платёжных данных. См. " + APPLE.format("политику конфиденциальности Apple") + " и " + GOOGLE.format("политику конфиденциальности Google") + ".",
        "web_h": "Веб-сайт",
        "web_p": "candelabra.eu не устанавливает файлы cookie для отслеживания и не загружает скрипты аналитики или рекламы. Веб-приложение хранит ваши проекты и настройки в вашем браузере (local storage и IndexedDB). Как любой веб-сервер, наш получает ваш IP-адрес и адрес запрошенной страницы, чтобы её выдать.",
        "kids_h": "Дети",
        "kids_p": "Candelabra — инструмент для специалистов по освещению и студентов. Он не собирает данные ни о ком, включая детей.",
        "chg_h": "Изменения",
        "chg_p": "Если эта политика изменится, новый текст будет опубликован здесь с датой.",
        "contact_h": "Контакт",
    },
    "pt-BR": {
        "name": "Português (Brasil)",
        "title": "Candelabra – política de privacidade",
        "h1": "Política de privacidade do Candelabra",
        "updated": "Última atualização: dezembro de 2026. O Candelabra se chamava Eulumdat antes da versão 2; esta política cobre os apps para iPhone, iPad, Mac e Android e o aplicativo web em candelabra.eu.",
        "short_h": "Em resumo",
        "s1": "Seus arquivos ficam no seu dispositivo. O Candelabra não tem conta, análise de uso, publicidade nem rastreamento.",
        "s2": "Não mantemos nenhum servidor que receba suas luminárias, projetos, plantas ou imagens.",
        "s3": "Algumas telas buscam imagens de mapa ou de satélite de outros provedores. Isso só acontece quando você abre essas telas.",
        "dev_h": "O que fica no seu dispositivo",
        "dev_p1": "Arquivos fotométricos (LDT, IES, TM-33, GLDF, arquivos de raios), espectros, plantas, folhas de dados, imagens, projetos e ajustes são lidos e guardados no seu dispositivo: no armazenamento próprio do app no iPhone, iPad e Mac, e no armazenamento do seu navegador no aplicativo web. Cálculos, relatórios e a leitura de texto em imagens rodam no seu dispositivo. Nada disso é enviado, nem a nós nem a ninguém.",
        "dev_p2": "Apagar o app, ou limpar os dados do site no navegador, remove tudo.",
        "net_h": "Quando o Candelabra usa a internet",
        "net_p": "Estas telas pedem imagens a outros provedores. Como em qualquer pedido na internet, o provedor vê seu endereço IP e a parte do mapa pedida. O Candelabra não envia mais nada a eles, e nenhum arquivo seu.",
        "th1": "Tela", "th2": "O que é buscado", "th3": "De onde",
        "r1a": "Mapa do local sob o projeto externo",
        "r1b": "Blocos de mapa da área mostrada",
        "r1c": "OpenStreetMap (" + OSM.format("política de privacidade") + "), e para os outros estilos de mapa OpenStreetMap France e OpenTopoMap",
        "r2a": "Globo (escolha de um lugar)",
        "r2b": "Imagens de satélite ou blocos de mapa da área mostrada, quando uma camada de detalhe está ligada",
        "r2c": "NASA GIBS / Earthdata, OpenStreetMap",
        "r3a": "Links para outros sites", "r3b": "Abertos no seu navegador", "r3c": "O site escolhido",
        "net_core": "O núcleo do app (abrir arquivos, diagramas, projetos, relatórios) funciona sem conexão com a internet.",
        "buy_h": "Compras",
        "buy_p": "O Candelabra Pro é comprado na App Store da Apple ou no Google Play, conforme o seu aparelho. A Apple ou o Google cuida do pagamento; não recebemos nome, endereço nem dados de pagamento. Veja " + APPLE.format("a política de privacidade da Apple") + " e " + GOOGLE.format("a do Google") + ".",
        "web_h": "O site",
        "web_p": "candelabra.eu não usa cookies de rastreamento nem carrega scripts de análise ou publicidade. O aplicativo web guarda seus projetos e ajustes no seu navegador (armazenamento local e IndexedDB). Como todo servidor web, o nosso recebe seu endereço IP e o endereço da página pedida para poder entregá-la.",
        "kids_h": "Crianças",
        "kids_p": "O Candelabra é uma ferramenta para profissionais e estudantes de iluminação. Não coleta dados de ninguém, crianças incluídas.",
        "chg_h": "Alterações",
        "chg_p": "Se esta política mudar, o novo texto será publicado aqui com a data.",
        "contact_h": "Contato",
    },
    "zh": {
        "name": "中文",
        "title": "Candelabra – 隐私政策",
        "h1": "Candelabra 隐私政策",
        "updated": "最后更新：2026 年 12 月。Candelabra 在第 2 版之前叫 Eulumdat；本政策适用于 iPhone、iPad、Mac 和 Android 上的应用，以及 candelabra.eu 上的网页应用。",
        "short_h": "概要",
        "s1": "你的文件留在你的设备上。Candelabra 没有账号、没有统计分析、没有广告，也不做跟踪。",
        "s2": "我们没有任何服务器接收你的灯具、项目、平面图或图片。",
        "s3": "部分视图会从其他提供方获取地图或卫星图片，只在你打开这些视图时才会发生。",
        "dev_h": "留在你设备上的内容",
        "dev_p1": "光度文件（LDT、IES、TM-33、GLDF、光线文件）、光谱、平面图、数据手册、图片、项目和设置都在你的设备上读取和保存：在 iPhone、iPad 和 Mac 上保存在应用自己的存储中，网页应用则保存在浏览器的存储中。计算、报告和图片中的文字识别都在你的设备上运行。这些内容不会上传给我们，也不会上传给任何人。",
        "dev_p2": "删除应用，或在浏览器中清除本网站的数据，即可将其移除。",
        "net_h": "Candelabra 何时使用网络",
        "net_p": "以下视图会向其他提供方请求图片。与任何网络请求一样，提供方能看到你的 IP 地址和所请求的地图区域。除此之外，Candelabra 不向它们发送任何内容，也不发送你的任何文件。",
        "th1": "视图", "th2": "获取的内容", "th3": "来源",
        "r1a": "室外设计下方的场地地图",
        "r1b": "所显示区域的地图瓦片",
        "r1c": "OpenStreetMap（" + OSM.format("隐私政策") + "），其他地图样式为 OpenStreetMap France 和 OpenTopoMap",
        "r2a": "地球仪（选择地点）",
        "r2b": "打开细节图层时，所显示区域的卫星图片或地图瓦片",
        "r2c": "NASA GIBS / Earthdata、OpenStreetMap",
        "r3a": "指向其他网站的链接", "r3b": "在你的浏览器中打开", "r3c": "你选择的网站",
        "net_core": "应用的核心功能（打开文件、图表、设计器、报告）无需网络连接即可使用。",
        "buy_h": "购买",
        "buy_p": "Candelabra Pro 通过 Apple 的 App Store 或 Google Play 购买，取决于您的设备。付款由 Apple 或 Google 处理；我们不会收到姓名、地址或付款信息。参见 " + APPLE.format("Apple 的隐私政策") + "和 " + GOOGLE.format("Google 的隐私政策") + "。",
        "web_h": "网站",
        "web_p": "candelabra.eu 不设置跟踪 Cookie，也不加载统计分析或广告脚本。网页应用把你的项目和设置保存在你的浏览器中（本地存储和 IndexedDB）。与所有网页服务器一样，我们的服务器会收到你的 IP 地址和所请求页面的地址，以便把页面发送给你。",
        "kids_h": "儿童",
        "kids_p": "Candelabra 是面向照明专业人员和学生的工具。它不收集任何人的数据，包括儿童。",
        "chg_h": "变更",
        "chg_p": "如本政策有变更，新的文本会连同日期发布在这里。",
        "contact_h": "联系方式",
    },
}

en = T["en"]
for code, texts in T.items():
    missing = set(en) - set(texts)
    assert not missing, f"{code}: missing {sorted(missing)}"


def t(key, tag, cls=""):
    c = f' class="{cls}"' if cls else ""
    return f'<{tag}{c} data-t="{key}">{en[key]}</{tag}>'


rows = "\n".join(
    " <tr>" + "".join(t(f"r{i}{c}", "td") for c in "abc") + "</tr>" for i in (1, 2, 3)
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
 a {{ color: #1a5fb4; }} .muted {{ color: #5c6575; }} li {{ margin: .3em 0; }}
 table {{ border-collapse: collapse; width: 100%; font-size: .93rem; }}
 td, th {{ text-align: left; padding: 6px 8px; border-bottom: 1px solid #e3e6ec; vertical-align: top; }}
 th {{ background: #f4f6f9; }} .top {{ display: flex; justify-content: space-between; align-items: center; }}
</style></head><body>
<p class="muted top"><a href="./">← Candelabra</a> <select id="lang" aria-label="Language">{options}</select></p>
{t("h1", "h1")}
{t("updated", "p", "muted")}
{t("short_h", "h2")}
<ul>
 {t("s1", "li")}
 {t("s2", "li")}
 {t("s3", "li")}
</ul>
{t("dev_h", "h2")}
{t("dev_p1", "p")}
{t("dev_p2", "p")}
{t("net_h", "h2")}
{t("net_p", "p")}
<table>
 <tr>{t("th1", "th")}{t("th2", "th")}{t("th3", "th")}</tr>
{rows}
</table>
{t("net_core", "p")}
{t("buy_h", "h2")}
{t("buy_p", "p")}
{t("web_h", "h2")}
{t("web_p", "p")}
{t("kids_h", "h2")}
{t("kids_p", "p")}
{t("chg_h", "h2")}
{t("chg_p", "p")}
{t("contact_h", "h2")}
<p>Holger Trahe · <a href="mailto:info@trahe.eu">info@trahe.eu</a></p>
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
out = pathlib.Path(__file__).resolve().parent.parent / "privacy.html"
out.write_text(page, encoding="utf-8")
print(f"wrote {out} ({len(page)} characters, {len(T)} languages)")
