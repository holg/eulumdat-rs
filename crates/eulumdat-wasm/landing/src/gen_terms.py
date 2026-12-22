#!/usr/bin/env python3
"""Writes ../terms.html: the terms of use in the landing page's languages.

English is in the markup (readers without scripts get it); the page puts the
chosen language's texts in place: `?lang=zh`, else the language the app and
the landing page keep (`eulumdat_language`), else the browser's.

A legal text: have it read by a lawyer before it is published. The German
text is the one that counts (`law_p`).
"""
import json
import pathlib

PRIVACY = '<a href="privacy.html">{}</a>'
CREDITS = '<a href="vischering-credits.html">{}</a>'

T = {
    "en": {
        "name": "English",
        "title": "Candelabra – terms of use",
        "h1": "Candelabra terms of use",
        "updated": "Last updated: December 2026. These terms cover the Candelabra apps for iPhone, iPad, Mac and Android and the web app at candelabra.eu.",
        "who_h": "Who offers Candelabra",
        "who_p": "Candelabra is made and offered by Holger Trahe, Germany. By installing or using Candelabra you accept these terms. Where you got the app from a store, the store's own terms apply as well.",
        "use_h": "What you may do",
        "use_p1": "You may use Candelabra for your own and your company's work, private or commercial, on the devices the store allows for your account. What you make with it (designs, reports, files) is yours.",
        "use_p2": "You may not sell, rent or pass on the app itself, remove its notices, or get around the purchase of Candelabra Pro. The open-source libraries inside Candelabra stay under their own licences, which give you further rights to that code.",
        "pro_h": "Candelabra Pro",
        "pro_p1": "Every tool is free to use. Candelabra Pro is a one-time purchase, with no subscription, that unlocks saving and exporting from the planning tools and editors and the PDF reports. It is valid for Candelabra 2 and its updates; a later major version may be a new purchase.",
        "pro_p2": "The purchase is made with the store (Apple App Store or Google Play), which handles payment, invoices, refunds and any right of withdrawal under its own rules. A purchase in one store does not unlock the app from another store.",
        "res_h": "Results are yours to check",
        "res_p1": "Candelabra calculates from the files and values you give it. Photometric files, datasheets, plans and digitized charts can be wrong or incomplete, and methods of calculation simplify. Results are an aid to planning and no substitute for the judgement of a qualified planner, for measurements on site, or for the checks that standards and authorities require.",
        "res_p2": "This holds in particular for emergency and escape-route lighting, road lighting and every other use where safety depends on the result: you are responsible for verifying the design and for its compliance with the rules that apply where it is built. The limit values built into the app are given without guarantee of being current or complete.",
        "data_h": "Your data and other providers' content",
        "data_p": "Your files stay on your device; see the " + PRIVACY.format("privacy policy") + ". Maps, satellite pictures, sample files and photographs shown in the app belong to their owners and are used under their licences (" + CREDITS.format("credits") + "); they may not be available at all times.",
        "lia_h": "Warranty and liability",
        "lia_p1": "Candelabra is developed with care, but software is never free of faults, and no particular result or fitness for a particular purpose is promised. Your statutory rights in case of defects are not affected.",
        "lia_p2": "We are liable without limit for intent and gross negligence, for injury to life, body or health, and where the law requires it (for example under product liability law). For slight negligence we are liable only for the breach of essential duties, and then limited to the damage that was foreseeable and typical; otherwise liability for slight negligence is excluded, including for lost profit, lost data and consequential damage.",
        "chg_h": "Changes",
        "chg_p": "The app and these terms may change. The current terms are published here with their date. Changes do not take away what you have already bought.",
        "law_h": "Law and language",
        "law_p": "German law applies. If you are a consumer, the mandatory consumer protection rules of the country you live in remain in force. These terms are offered in several languages; where the versions differ, the German text counts. If one provision is invalid, the rest remains valid.",
        "contact_h": "Contact",
    },
    "de": {
        "name": "Deutsch",
        "title": "Candelabra – Nutzungsbedingungen",
        "h1": "Nutzungsbedingungen von Candelabra",
        "updated": "Stand: Dezember 2026. Diese Bedingungen gelten für die Candelabra-Apps für iPhone, iPad, Mac und Android und für die Web-App auf candelabra.eu.",
        "who_h": "Wer Candelabra anbietet",
        "who_p": "Candelabra wird von Holger Trahe, Deutschland, entwickelt und angeboten. Mit der Installation oder Nutzung von Candelabra akzeptieren Sie diese Bedingungen. Wenn Sie die App aus einem Store bezogen haben, gelten zusätzlich dessen Bedingungen.",
        "use_h": "Was Sie tun dürfen",
        "use_p1": "Sie dürfen Candelabra für Ihre eigene Arbeit und die Ihres Unternehmens nutzen, privat wie gewerblich, auf den Geräten, die der Store für Ihr Konto zulässt. Was Sie damit erstellen (Planungen, Berichte, Dateien), gehört Ihnen.",
        "use_p2": "Sie dürfen die App selbst nicht verkaufen, vermieten oder weitergeben, ihre Hinweise nicht entfernen und den Kauf von Candelabra Pro nicht umgehen. Die in Candelabra enthaltenen Open-Source-Bibliotheken bleiben unter ihren eigenen Lizenzen, die Ihnen weitergehende Rechte an diesem Code geben.",
        "pro_h": "Candelabra Pro",
        "pro_p1": "Alle Werkzeuge sind kostenlos nutzbar. Candelabra Pro ist ein einmaliger Kauf ohne Abonnement, der das Speichern und Exportieren aus den Planungswerkzeugen und Editoren sowie die PDF-Berichte freischaltet. Er gilt für Candelabra 2 und dessen Updates; eine spätere Hauptversion kann ein neuer Kauf sein.",
        "pro_p2": "Der Kauf erfolgt über den Store (Apple App Store oder Google Play), der Zahlung, Rechnung, Erstattungen und ein etwaiges Widerrufsrecht nach seinen eigenen Regeln abwickelt. Ein Kauf in einem Store schaltet die App aus einem anderen Store nicht frei.",
        "res_h": "Ergebnisse sind von Ihnen zu prüfen",
        "res_p1": "Candelabra rechnet mit den Dateien und Werten, die Sie eingeben. Photometrische Dateien, Datenblätter, Pläne und digitalisierte Diagramme können fehlerhaft oder unvollständig sein, und Berechnungsverfahren vereinfachen. Die Ergebnisse sind eine Planungshilfe und ersetzen weder das Urteil einer fachkundigen Planerin oder eines fachkundigen Planers noch Messungen vor Ort oder die Nachweise, die Normen und Behörden verlangen.",
        "res_p2": "Das gilt besonders für Not- und Sicherheitsbeleuchtung, Straßenbeleuchtung und jede andere Anwendung, bei der die Sicherheit vom Ergebnis abhängt: Sie sind dafür verantwortlich, die Planung zu überprüfen und die am Ort der Ausführung geltenden Vorschriften einzuhalten. Die in der App hinterlegten Grenzwerte werden ohne Gewähr für Aktualität und Vollständigkeit angegeben.",
        "data_h": "Ihre Daten und Inhalte anderer Anbieter",
        "data_p": "Ihre Dateien bleiben auf Ihrem Gerät; siehe die " + PRIVACY.format("Datenschutzerklärung") + ". Karten, Satellitenbilder, Beispieldateien und Fotos in der App gehören ihren Rechteinhabern und werden unter deren Lizenzen genutzt (" + CREDITS.format("Nachweise") + "); sie stehen möglicherweise nicht jederzeit zur Verfügung.",
        "lia_h": "Gewährleistung und Haftung",
        "lia_p1": "Candelabra wird sorgfältig entwickelt, Software ist jedoch nie fehlerfrei, und ein bestimmtes Ergebnis oder die Eignung für einen bestimmten Zweck wird nicht zugesichert. Ihre gesetzlichen Rechte bei Mängeln bleiben unberührt.",
        "lia_p2": "Wir haften unbeschränkt bei Vorsatz und grober Fahrlässigkeit, bei Verletzung von Leben, Körper oder Gesundheit sowie soweit das Gesetz es zwingend vorsieht (etwa nach dem Produkthaftungsgesetz). Bei leichter Fahrlässigkeit haften wir nur für die Verletzung wesentlicher Vertragspflichten und dann begrenzt auf den vorhersehbaren, vertragstypischen Schaden; im Übrigen ist die Haftung für leichte Fahrlässigkeit ausgeschlossen, auch für entgangenen Gewinn, Datenverlust und Folgeschäden.",
        "chg_h": "Änderungen",
        "chg_p": "Die App und diese Bedingungen können sich ändern. Die aktuellen Bedingungen werden hier mit ihrem Datum veröffentlicht. Änderungen nehmen Ihnen nicht, was Sie bereits gekauft haben.",
        "law_h": "Recht und Sprache",
        "law_p": "Es gilt deutsches Recht. Sind Sie Verbraucherin oder Verbraucher, bleiben die zwingenden Verbraucherschutzvorschriften des Landes, in dem Sie wohnen, anwendbar. Diese Bedingungen werden in mehreren Sprachen angeboten; bei Abweichungen gilt der deutsche Text. Ist eine Bestimmung unwirksam, bleiben die übrigen wirksam.",
        "contact_h": "Kontakt",
    },
    "fr": {
        "name": "Français",
        "title": "Candelabra – conditions d’utilisation",
        "h1": "Conditions d’utilisation de Candelabra",
        "updated": "Dernière mise à jour : décembre 2026. Ces conditions s’appliquent aux applications Candelabra pour iPhone, iPad, Mac et Android et à l’application web sur candelabra.eu.",
        "who_h": "Qui propose Candelabra",
        "who_p": "Candelabra est développé et proposé par Holger Trahe, Allemagne. En installant ou en utilisant Candelabra, vous acceptez ces conditions. Si vous avez obtenu l’application dans une boutique, les conditions de celle-ci s’appliquent également.",
        "use_h": "Ce que vous pouvez faire",
        "use_p1": "Vous pouvez utiliser Candelabra pour votre propre travail et celui de votre entreprise, à titre privé ou professionnel, sur les appareils que la boutique autorise pour votre compte. Ce que vous créez avec (projets, rapports, fichiers) vous appartient.",
        "use_p2": "Vous ne pouvez pas vendre, louer ou transmettre l’application elle-même, en retirer les mentions, ni contourner l’achat de Candelabra Pro. Les bibliothèques open source contenues dans Candelabra restent soumises à leurs propres licences, qui vous donnent des droits plus étendus sur ce code.",
        "pro_h": "Candelabra Pro",
        "pro_p1": "Tous les outils sont gratuits à l’usage. Candelabra Pro est un achat unique, sans abonnement, qui débloque l’enregistrement et l’export depuis les outils de conception et les éditeurs ainsi que les rapports PDF. Il vaut pour Candelabra 2 et ses mises à jour ; une version majeure ultérieure peut faire l’objet d’un nouvel achat.",
        "pro_p2": "L’achat se fait auprès de la boutique (Apple App Store ou Google Play), qui gère le paiement, les factures, les remboursements et un éventuel droit de rétractation selon ses propres règles. Un achat dans une boutique ne débloque pas l’application d’une autre boutique.",
        "res_h": "Les résultats sont à vérifier par vous",
        "res_p1": "Candelabra calcule à partir des fichiers et des valeurs que vous lui donnez. Les fichiers photométriques, fiches techniques, plans et courbes numérisées peuvent être erronés ou incomplets, et les méthodes de calcul simplifient. Les résultats sont une aide à la conception et ne remplacent ni le jugement d’un concepteur qualifié, ni les mesures sur site, ni les justificatifs exigés par les normes et les autorités.",
        "res_p2": "Cela vaut en particulier pour l’éclairage de sécurité et d’évacuation, l’éclairage routier et tout autre usage où la sécurité dépend du résultat : il vous appartient de vérifier le projet et sa conformité aux règles applicables sur le lieu de réalisation. Les valeurs limites intégrées à l’application sont données sans garantie d’actualité ni d’exhaustivité.",
        "data_h": "Vos données et les contenus d’autres fournisseurs",
        "data_p": "Vos fichiers restent sur votre appareil ; voir la " + PRIVACY.format("politique de confidentialité") + ". Les cartes, images satellite, fichiers d’exemple et photographies affichés dans l’application appartiennent à leurs titulaires et sont utilisés sous leurs licences (" + CREDITS.format("crédits") + ") ; ils peuvent ne pas être disponibles à tout moment.",
        "lia_h": "Garantie et responsabilité",
        "lia_p1": "Candelabra est développé avec soin, mais un logiciel n’est jamais exempt de défauts, et aucun résultat particulier ni aucune aptitude à un usage particulier n’est promis. Vos droits légaux en cas de défaut ne sont pas affectés.",
        "lia_p2": "Notre responsabilité est illimitée en cas de faute intentionnelle ou de négligence grave, d’atteinte à la vie, au corps ou à la santé, et lorsque la loi l’impose (par exemple en matière de responsabilité du fait des produits). En cas de négligence légère, nous ne répondons que de la violation d’obligations essentielles, et dans la limite du dommage prévisible et typique ; pour le reste, la responsabilité pour négligence légère est exclue, y compris pour le manque à gagner, la perte de données et les dommages indirects.",
        "chg_h": "Modifications",
        "chg_p": "L’application et ces conditions peuvent évoluer. Les conditions en vigueur sont publiées ici avec leur date. Les modifications ne vous retirent pas ce que vous avez déjà acheté.",
        "law_h": "Droit applicable et langue",
        "law_p": "Le droit allemand s’applique. Si vous êtes consommateur, les règles impératives de protection des consommateurs de votre pays de résidence restent applicables. Ces conditions sont proposées en plusieurs langues ; en cas de divergence, le texte allemand fait foi. Si une disposition est invalide, les autres restent valables.",
        "contact_h": "Contact",
    },
    "es": {
        "name": "Español",
        "title": "Candelabra – condiciones de uso",
        "h1": "Condiciones de uso de Candelabra",
        "updated": "Última actualización: diciembre de 2026. Estas condiciones se aplican a las aplicaciones Candelabra para iPhone, iPad, Mac y Android y a la aplicación web de candelabra.eu.",
        "who_h": "Quién ofrece Candelabra",
        "who_p": "Candelabra es desarrollado y ofrecido por Holger Trahe, Alemania. Al instalar o usar Candelabra acepta estas condiciones. Si obtuvo la aplicación en una tienda, se aplican además las condiciones de esa tienda.",
        "use_h": "Lo que puede hacer",
        "use_p1": "Puede usar Candelabra para su propio trabajo y el de su empresa, con fines privados o comerciales, en los dispositivos que la tienda permita para su cuenta. Lo que cree con ella (proyectos, informes, archivos) es suyo.",
        "use_p2": "No puede vender, alquilar ni ceder la aplicación en sí, quitar sus avisos ni eludir la compra de Candelabra Pro. Las bibliotecas de código abierto incluidas en Candelabra siguen bajo sus propias licencias, que le otorgan derechos más amplios sobre ese código.",
        "pro_h": "Candelabra Pro",
        "pro_p1": "Todas las herramientas son de uso gratuito. Candelabra Pro es una compra única, sin suscripción, que desbloquea guardar y exportar desde las herramientas de diseño y los editores, así como los informes PDF. Es válida para Candelabra 2 y sus actualizaciones; una versión principal posterior puede requerir una nueva compra.",
        "pro_p2": "La compra se realiza en la tienda (Apple App Store o Google Play), que gestiona el pago, las facturas, los reembolsos y el posible derecho de desistimiento según sus propias normas. Una compra en una tienda no desbloquea la aplicación de otra tienda.",
        "res_h": "Los resultados debe comprobarlos usted",
        "res_p1": "Candelabra calcula a partir de los archivos y valores que usted introduce. Los archivos fotométricos, las hojas de datos, los planos y las curvas digitalizadas pueden ser erróneos o incompletos, y los métodos de cálculo simplifican. Los resultados son una ayuda al diseño y no sustituyen el criterio de un proyectista cualificado, las mediciones in situ ni las comprobaciones que exigen las normas y las autoridades.",
        "res_p2": "Esto vale en especial para el alumbrado de emergencia y de evacuación, el alumbrado vial y cualquier otro uso en el que la seguridad dependa del resultado: usted es responsable de verificar el proyecto y su conformidad con las normas aplicables en el lugar de ejecución. Los valores límite incluidos en la aplicación se ofrecen sin garantía de vigencia ni de exhaustividad.",
        "data_h": "Sus datos y los contenidos de otros proveedores",
        "data_p": "Sus archivos permanecen en su dispositivo; consulte la " + PRIVACY.format("política de privacidad") + ". Los mapas, imágenes de satélite, archivos de ejemplo y fotografías que muestra la aplicación pertenecen a sus titulares y se usan bajo sus licencias (" + CREDITS.format("créditos") + "); pueden no estar disponibles en todo momento.",
        "lia_h": "Garantía y responsabilidad",
        "lia_p1": "Candelabra se desarrolla con cuidado, pero el software nunca está libre de fallos, y no se promete ningún resultado concreto ni la idoneidad para un fin determinado. Sus derechos legales en caso de defectos no se ven afectados.",
        "lia_p2": "Respondemos sin límite en caso de dolo y negligencia grave, de daños a la vida, la integridad física o la salud, y cuando la ley lo exija (por ejemplo, en materia de responsabilidad por productos). En caso de negligencia leve solo respondemos por el incumplimiento de obligaciones esenciales, y limitado al daño previsible y típico; por lo demás, queda excluida la responsabilidad por negligencia leve, incluidos el lucro cesante, la pérdida de datos y los daños indirectos.",
        "chg_h": "Cambios",
        "chg_p": "La aplicación y estas condiciones pueden cambiar. Las condiciones vigentes se publican aquí con su fecha. Los cambios no le quitan lo que ya ha comprado.",
        "law_h": "Derecho aplicable e idioma",
        "law_p": "Se aplica el derecho alemán. Si usted es consumidor, siguen siendo aplicables las normas imperativas de protección de los consumidores de su país de residencia. Estas condiciones se ofrecen en varios idiomas; en caso de discrepancia prevalece el texto alemán. Si una disposición es inválida, las demás siguen siendo válidas.",
        "contact_h": "Contacto",
    },
    "it": {
        "name": "Italiano",
        "title": "Candelabra – condizioni d’uso",
        "h1": "Condizioni d’uso di Candelabra",
        "updated": "Ultimo aggiornamento: dicembre 2026. Queste condizioni valgono per le app Candelabra per iPhone, iPad, Mac e Android e per l’app web su candelabra.eu.",
        "who_h": "Chi offre Candelabra",
        "who_p": "Candelabra è sviluppato e offerto da Holger Trahe, Germania. Installando o usando Candelabra accetti queste condizioni. Se hai ottenuto l’app da uno store, valgono anche le condizioni di quello store.",
        "use_h": "Che cosa puoi fare",
        "use_p1": "Puoi usare Candelabra per il tuo lavoro e per quello della tua azienda, a scopo privato o commerciale, sui dispositivi che lo store consente per il tuo account. Ciò che crei (progetti, report, file) è tuo.",
        "use_p2": "Non puoi vendere, noleggiare o cedere l’app stessa, rimuoverne le note né aggirare l’acquisto di Candelabra Pro. Le librerie open source contenute in Candelabra restano soggette alle proprie licenze, che ti danno diritti più ampi su quel codice.",
        "pro_h": "Candelabra Pro",
        "pro_p1": "Tutti gli strumenti si usano gratuitamente. Candelabra Pro è un acquisto unico, senza abbonamento, che sblocca il salvataggio e l’esportazione dagli strumenti di progettazione e dagli editor e i report PDF. Vale per Candelabra 2 e i suoi aggiornamenti; una versione principale successiva può richiedere un nuovo acquisto.",
        "pro_p2": "L’acquisto avviene presso lo store (Apple App Store o Google Play), che gestisce pagamento, fatture, rimborsi ed eventuale diritto di recesso secondo le proprie regole. Un acquisto in uno store non sblocca l’app di un altro store.",
        "res_h": "I risultati vanno verificati da te",
        "res_p1": "Candelabra calcola a partire dai file e dai valori che fornisci. File fotometrici, schede tecniche, planimetrie e curve digitalizzate possono essere errati o incompleti, e i metodi di calcolo semplificano. I risultati sono un aiuto alla progettazione e non sostituiscono il giudizio di un progettista qualificato, le misure in sito né le verifiche richieste da norme e autorità.",
        "res_p2": "Ciò vale in particolare per l’illuminazione di emergenza e delle vie di esodo, l’illuminazione stradale e ogni altro uso in cui la sicurezza dipende dal risultato: sei responsabile di verificare il progetto e la sua conformità alle regole applicabili nel luogo di realizzazione. I valori limite inclusi nell’app sono forniti senza garanzia di attualità e completezza.",
        "data_h": "I tuoi dati e i contenuti di altri fornitori",
        "data_p": "I tuoi file restano sul tuo dispositivo; vedi l’" + PRIVACY.format("informativa sulla privacy") + ". Mappe, immagini satellitari, file di esempio e fotografie mostrati nell’app appartengono ai rispettivi titolari e sono usati secondo le loro licenze (" + CREDITS.format("crediti") + "); potrebbero non essere sempre disponibili.",
        "lia_h": "Garanzia e responsabilità",
        "lia_p1": "Candelabra è sviluppato con cura, ma il software non è mai privo di difetti, e non si promette alcun risultato particolare né l’idoneità a uno scopo particolare. I tuoi diritti di legge in caso di difetti restano invariati.",
        "lia_p2": "Rispondiamo senza limiti per dolo e colpa grave, per lesioni alla vita, al corpo o alla salute e dove la legge lo impone (ad esempio per la responsabilità da prodotto). Per colpa lieve rispondiamo solo della violazione di obblighi essenziali, e nei limiti del danno prevedibile e tipico; per il resto la responsabilità per colpa lieve è esclusa, anche per mancato guadagno, perdita di dati e danni indiretti.",
        "chg_h": "Modifiche",
        "chg_p": "L’app e queste condizioni possono cambiare. Le condizioni in vigore sono pubblicate qui con la loro data. Le modifiche non ti tolgono ciò che hai già acquistato.",
        "law_h": "Legge applicabile e lingua",
        "law_p": "Si applica il diritto tedesco. Se sei un consumatore, restano applicabili le norme imperative a tutela dei consumatori del paese in cui risiedi. Queste condizioni sono offerte in più lingue; in caso di differenze prevale il testo tedesco. Se una disposizione è invalida, le altre restano valide.",
        "contact_h": "Contatto",
    },
    "ru": {
        "name": "Русский",
        "title": "Candelabra – условия использования",
        "h1": "Условия использования Candelabra",
        "updated": "Последнее обновление: декабрь 2026 г. Эти условия действуют для приложений Candelabra для iPhone, iPad, Mac и Android и для веб-приложения на candelabra.eu.",
        "who_h": "Кто предлагает Candelabra",
        "who_p": "Candelabra разрабатывает и предлагает Хольгер Траэ (Holger Trahe), Германия. Устанавливая или используя Candelabra, вы принимаете эти условия. Если вы получили приложение в магазине приложений, действуют также условия этого магазина.",
        "use_h": "Что вам разрешено",
        "use_p1": "Вы можете использовать Candelabra для своей работы и работы своей компании, в личных и коммерческих целях, на устройствах, которые магазин допускает для вашей учётной записи. Всё, что вы создаёте (проекты, отчёты, файлы), принадлежит вам.",
        "use_p2": "Нельзя продавать, сдавать в аренду или передавать само приложение, удалять его уведомления и обходить покупку Candelabra Pro. Библиотеки с открытым исходным кодом в составе Candelabra остаются под собственными лицензиями, которые дают вам более широкие права на этот код.",
        "pro_h": "Candelabra Pro",
        "pro_p1": "Всеми инструментами можно пользоваться бесплатно. Candelabra Pro – разовая покупка без подписки, которая открывает сохранение и экспорт из инструментов проектирования и редакторов, а также отчёты PDF. Она действует для Candelabra 2 и его обновлений; следующая основная версия может потребовать новой покупки.",
        "pro_p2": "Покупка совершается в магазине (Apple App Store или Google Play), который по своим правилам ведёт оплату, счета, возвраты и возможное право на отказ от договора. Покупка в одном магазине не открывает приложение из другого магазина.",
        "res_h": "Результаты проверяете вы",
        "res_p1": "Candelabra считает по файлам и значениям, которые вы задаёте. Фотометрические файлы, паспорта изделий, планы и оцифрованные графики могут быть ошибочными или неполными, а методы расчёта упрощают. Результаты – это помощь в проектировании; они не заменяют суждение квалифицированного проектировщика, измерения на объекте и проверки, которых требуют нормы и органы надзора.",
        "res_p2": "Это особенно относится к аварийному и эвакуационному освещению, освещению дорог и любому другому применению, где от результата зависит безопасность: вы отвечаете за проверку проекта и его соответствие правилам, действующим в месте строительства. Предельные значения, заложенные в приложение, приводятся без гарантии актуальности и полноты.",
        "data_h": "Ваши данные и материалы других поставщиков",
        "data_p": "Ваши файлы остаются на вашем устройстве; см. " + PRIVACY.format("политику конфиденциальности") + ". Карты, спутниковые снимки, примеры файлов и фотографии в приложении принадлежат их правообладателям и используются по их лицензиям (" + CREDITS.format("источники") + "); они могут быть доступны не всегда.",
        "lia_h": "Гарантия и ответственность",
        "lia_p1": "Candelabra разрабатывается тщательно, но программ без ошибок не бывает, и ни определённый результат, ни пригодность для определённой цели не обещаются. Ваши законные права при недостатках не затрагиваются.",
        "lia_p2": "Мы отвечаем без ограничений за умысел и грубую неосторожность, за вред жизни, телу или здоровью и там, где этого требует закон (например, по закону об ответственности за продукцию). При лёгкой неосторожности мы отвечаем только за нарушение существенных обязанностей и в пределах предвидимого, типичного ущерба; в остальном ответственность за лёгкую неосторожность исключена, в том числе за упущенную выгоду, потерю данных и косвенный ущерб.",
        "chg_h": "Изменения",
        "chg_p": "Приложение и эти условия могут меняться. Действующие условия публикуются здесь с датой. Изменения не отнимают у вас то, что вы уже купили.",
        "law_h": "Право и язык",
        "law_p": "Применяется право Германии. Если вы потребитель, сохраняют силу обязательные нормы защиты потребителей страны, где вы живёте. Эти условия предлагаются на нескольких языках; при расхождениях действует немецкий текст. Если одно положение недействительно, остальные остаются в силе.",
        "contact_h": "Контакт",
    },
    "pt-BR": {
        "name": "Português (Brasil)",
        "title": "Candelabra – termos de uso",
        "h1": "Termos de uso do Candelabra",
        "updated": "Última atualização: dezembro de 2026. Estes termos valem para os aplicativos Candelabra para iPhone, iPad, Mac e Android e para o aplicativo web em candelabra.eu.",
        "who_h": "Quem oferece o Candelabra",
        "who_p": "O Candelabra é desenvolvido e oferecido por Holger Trahe, Alemanha. Ao instalar ou usar o Candelabra, você aceita estes termos. Se você obteve o aplicativo em uma loja, os termos dessa loja também se aplicam.",
        "use_h": "O que você pode fazer",
        "use_p1": "Você pode usar o Candelabra no seu trabalho e no da sua empresa, para fins privados ou comerciais, nos dispositivos que a loja permite para a sua conta. O que você cria com ele (projetos, relatórios, arquivos) é seu.",
        "use_p2": "Você não pode vender, alugar ou repassar o aplicativo em si, remover os seus avisos nem contornar a compra do Candelabra Pro. As bibliotecas de código aberto contidas no Candelabra continuam sob as suas próprias licenças, que dão a você direitos mais amplos sobre esse código.",
        "pro_h": "Candelabra Pro",
        "pro_p1": "Todas as ferramentas são de uso gratuito. O Candelabra Pro é uma compra única, sem assinatura, que libera salvar e exportar a partir das ferramentas de projeto e dos editores e os relatórios PDF. Vale para o Candelabra 2 e as suas atualizações; uma versão principal posterior pode exigir uma nova compra.",
        "pro_p2": "A compra é feita na loja (Apple App Store ou Google Play), que cuida do pagamento, das faturas, dos reembolsos e de um eventual direito de arrependimento conforme as suas próprias regras. Uma compra em uma loja não libera o aplicativo de outra loja.",
        "res_h": "Os resultados devem ser verificados por você",
        "res_p1": "O Candelabra calcula a partir dos arquivos e valores que você fornece. Arquivos fotométricos, fichas técnicas, plantas e curvas digitalizadas podem estar errados ou incompletos, e os métodos de cálculo simplificam. Os resultados são um auxílio ao projeto e não substituem o julgamento de um projetista qualificado, as medições no local nem as verificações exigidas por normas e autoridades.",
        "res_p2": "Isso vale em especial para a iluminação de emergência e de rotas de fuga, a iluminação viária e qualquer outro uso em que a segurança dependa do resultado: você é responsável por verificar o projeto e a sua conformidade com as regras aplicáveis no local da obra. Os valores-limite incluídos no aplicativo são fornecidos sem garantia de atualidade ou de completude.",
        "data_h": "Seus dados e conteúdos de outros provedores",
        "data_p": "Seus arquivos ficam no seu dispositivo; veja a " + PRIVACY.format("política de privacidade") + ". Mapas, imagens de satélite, arquivos de exemplo e fotografias mostrados no aplicativo pertencem aos seus titulares e são usados sob as suas licenças (" + CREDITS.format("créditos") + "); podem não estar disponíveis o tempo todo.",
        "lia_h": "Garantia e responsabilidade",
        "lia_p1": "O Candelabra é desenvolvido com cuidado, mas software nunca está livre de falhas, e não se promete nenhum resultado específico nem a adequação a um fim específico. Os seus direitos legais em caso de defeitos não são afetados.",
        "lia_p2": "Respondemos sem limite por dolo e culpa grave, por danos à vida, ao corpo ou à saúde e quando a lei o exigir (por exemplo, na responsabilidade pelo produto). Por culpa leve respondemos apenas pela violação de obrigações essenciais, e limitado ao dano previsível e típico; no mais, a responsabilidade por culpa leve fica excluída, inclusive por lucros cessantes, perda de dados e danos indiretos.",
        "chg_h": "Alterações",
        "chg_p": "O aplicativo e estes termos podem mudar. Os termos vigentes são publicados aqui com a sua data. As alterações não tiram de você o que já comprou.",
        "law_h": "Lei aplicável e idioma",
        "law_p": "Aplica-se o direito alemão. Se você é consumidor, continuam valendo as normas obrigatórias de proteção ao consumidor do país onde você mora. Estes termos são oferecidos em vários idiomas; em caso de divergência, prevalece o texto alemão. Se uma disposição for inválida, as demais continuam válidas.",
        "contact_h": "Contato",
    },
    "zh": {
        "name": "中文",
        "title": "Candelabra – 使用条款",
        "h1": "Candelabra 使用条款",
        "updated": "最后更新：2026 年 12 月。本条款适用于 iPhone、iPad、Mac 和 Android 版 Candelabra 应用以及 candelabra.eu 上的网页应用。",
        "who_h": "Candelabra 的提供者",
        "who_p": "Candelabra 由德国的 Holger Trahe 开发并提供。安装或使用 Candelabra 即表示您接受本条款。如果您从应用商店获得本应用，该商店自身的条款同样适用。",
        "use_h": "您可以做什么",
        "use_p1": "您可以在商店为您的账户允许的设备上，将 Candelabra 用于您本人和您公司的工作，无论私人还是商业用途。您用它制作的内容（设计、报告、文件）归您所有。",
        "use_p2": "您不得出售、出租或转让应用本身，不得移除其中的声明，也不得规避 Candelabra Pro 的购买。Candelabra 中包含的开源库仍适用其各自的许可证，这些许可证就相应代码赋予您更多权利。",
        "pro_h": "Candelabra Pro",
        "pro_p1": "所有工具均可免费使用。Candelabra Pro 为一次性购买，无订阅，用于解锁规划工具和编辑器中的保存与导出以及 PDF 报告。它适用于 Candelabra 2 及其更新；以后的主要版本可能需要重新购买。",
        "pro_p2": "购买通过应用商店（Apple App Store 或 Google Play）进行，付款、发票、退款以及可能的撤回权均由商店按其自身规则处理。在一个商店的购买不会解锁来自另一个商店的应用。",
        "res_h": "结果须由您核查",
        "res_p1": "Candelabra 根据您提供的文件和数值进行计算。光度文件、产品规格书、平面图和数字化的曲线可能有误或不完整，计算方法也有所简化。计算结果是规划的辅助，不能替代合格设计人员的判断、现场测量，或标准和主管部门要求的验证。",
        "res_p2": "这尤其适用于应急照明和疏散照明、道路照明以及任何安全取决于计算结果的用途：您有责任核实设计，并确保其符合建设所在地适用的规定。应用内置的限值不保证其现行有效或完整。",
        "data_h": "您的数据与其他提供者的内容",
        "data_p": "您的文件保留在您的设备上，详见" + PRIVACY.format("隐私政策") + "。应用中显示的地图、卫星图像、示例文件和照片归其权利人所有，并按其许可使用（" + CREDITS.format("来源说明") + "）；它们未必随时可用。",
        "lia_h": "保证与责任",
        "lia_p1": "Candelabra 经过认真开发，但软件不可能完全没有缺陷，我们不承诺任何特定结果或适用于特定用途。您在出现缺陷时依法享有的权利不受影响。",
        "lia_p2": "对于故意和重大过失、对生命、身体或健康的损害，以及法律强制规定的情形（例如产品责任法），我们承担无限责任。对于轻微过失，我们仅对违反基本义务承担责任，且以可预见的典型损害为限；除此之外，轻微过失的责任予以排除，包括利润损失、数据丢失和间接损害。",
        "chg_h": "变更",
        "chg_p": "应用和本条款可能发生变化。现行条款连同日期在此公布。变更不会取消您已购买的内容。",
        "law_h": "适用法律与语言",
        "law_p": "适用德国法律。如果您是消费者，您居住国的强制性消费者保护规定仍然适用。本条款以多种语言提供；各版本不一致时，以德文文本为准。如某一条款无效，其余条款仍然有效。",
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
{t("who_h", "h2")}
{t("who_p", "p")}
{t("use_h", "h2")}
{t("use_p1", "p")}
{t("use_p2", "p")}
{t("pro_h", "h2")}
{t("pro_p1", "p")}
{t("pro_p2", "p")}
{t("res_h", "h2")}
{t("res_p1", "p")}
{t("res_p2", "p")}
{t("data_h", "h2")}
{t("data_p", "p")}
{t("lia_h", "h2")}
{t("lia_p1", "p")}
{t("lia_p2", "p")}
{t("chg_h", "h2")}
{t("chg_p", "p")}
{t("law_h", "h2")}
{t("law_p", "p")}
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
out = pathlib.Path(__file__).resolve().parent.parent / "terms.html"
out.write_text(page, encoding="utf-8")
print(f"wrote {out} ({len(page)} characters, {len(T)} languages)")
