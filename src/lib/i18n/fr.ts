import type { MessageKey } from "./en";

/** French interface strings. The type requires every English key. */
export const fr: Record<MessageKey, string> = {
  "app.title": "Media Downloader",
  "app.description": "Votre espace de bureau pour télécharger des médias.",
  "app.skip": "Aller au contenu",
  "app.footer": "Espace de bureau",
  "app.version": "v0.1.0 · Accès anticipé",
  "app.badge": "Accès anticipé",
  "app.eyebrow": "Votre espace",

  "nav.label": "Navigation principale",
  "nav.new": "Nouveau",
  "nav.downloads": "Téléchargements",
  "nav.settings": "Paramètres",

  "view.new.title": "Ajoutez votre prochain média",
  "view.new.subtitle": "Tout commence par un lien. Tout reste au même endroit.",
  "view.downloads.title": "Téléchargements",
  "view.downloads.subtitle": "Vos téléchargements apparaîtront ici.",
  "view.settings.title": "Paramètres",
  "view.settings.subtitle":
    "Choisissez un dossier de téléchargement et vérifiez vos outils locaux.",

  "url.heading": "URL du média",
  "url.label": "URL publique du média",
  "url.analyzing": "Analyse…",
  "url.submit": "Analyser le média",
  "url.help":
    "Médias publics uniquement. L’analyse récupère les métadonnées ; elle ne lance aucun téléchargement.",

  "home.downloads.heading": "Téléchargements",
  "home.downloads.none": "Téléchargements en attente et récents",
  "home.downloads.summary": "{active} en cours · {total} dans cette session",
  "home.downloads.view": "Voir les téléchargements",
  "home.download.starting": "Démarrage…",
  "home.download.start": "Télécharger la sortie choisie",
  "home.download.destination":
    "Utilise la destination enregistrée dans les paramètres.",

  "queue.heading": "Rien en cours",
  "queue.body":
    "Analysez une URL de média publique, choisissez une sortie et lancez un téléchargement. Les téléchargements en attente et récents apparaîtront ici.",
  "queue.back": "Retour à « Nouveau média »",
  "queue.list": "Liste des téléchargements",
  "queue.slots": "{running} sur {limit} en cours · {queued} en attente",

  "settings.language.heading": "Langue",
  "settings.language.description":
    "Langue de l’interface. Par défaut : celle du système.",
  "settings.language.label": "Langue de l’interface",

  "preview.heading": "Aperçu du média",
  "preview.state.analyzing": "Analyse…",
  "preview.state.ready": "Métadonnées prêtes",
  "preview.state.error": "Action requise",
  "preview.state.waiting": "En attente d’un lien",
  "preview.pending.changed": "URL modifiée pendant l’analyse",
  "preview.pending.title": "Analyse du média…",
  "preview.pending.changedBody":
    "Attendez la fin de la vérification en cours, puis analysez la nouvelle URL. Le résultat précédent sera ignoré.",
  "preview.pending.body":
    "Récupération des métadonnées uniquement. Vous pouvez continuer à modifier l’URL ou naviguer. Cela peut prendre jusqu’à 30 secondes.",
  "preview.openSettings": "Ouvrir les paramètres",
  "preview.empty.title": "Votre média commence ici",
  "preview.empty.body":
    "Collez une URL de média publique ci-dessus et sélectionnez « Analyser le média » pour voir ses métadonnées et ses formats sources.",

  "media.thumbnailAlt": "Miniature de {title}",
  "media.thisMedia": "ce média",
  "media.thumbnailUnavailable": "Miniature indisponible",
  "media.untitled": "Média sans titre",
  "media.uploader": "Auteur",
  "media.uploaderUnknown": "Auteur inconnu",
  "media.duration": "Durée",
  "media.durationUnknown": "Durée inconnue",
  "media.formats.heading": "Formats sources disponibles",
  "media.formats.help":
    "Conteneurs et flux signalés par yt-dlp. Les tailles décrivent les flux sources, pas le fichier converti.",
  "media.formats.none": "Aucune information de format pour ce média.",
  "media.formats.colFormat": "Format / conteneur",
  "media.formats.colStreams": "Flux",
  "media.formats.colDetails": "Détails",
  "media.formats.containerUnknown": "Conteneur inconnu",
  "media.formats.audio": "Audio",
  "media.formats.video": "Vidéo",
  "media.formats.none.codec": "Aucun",
  "media.formats.unknown.codec": "Inconnu",

  "stream.audioVideo": "Audio + vidéo",
  "stream.audioOnly": "Audio seul",
  "stream.videoOnly": "Vidéo seule",
  "stream.audioVideoUnknown": "Audio · vidéo inconnue",
  "stream.videoAudioUnknown": "Vidéo · audio inconnu",
  "stream.none": "Aucun flux audio/vidéo",
  "stream.videoUnknownNoAudio": "Vidéo inconnue · sans audio",
  "stream.audioUnknownNoVideo": "Audio inconnu · sans vidéo",
  "stream.unknown": "Flux inconnus",
  "format.audioBitrate": "Audio {value} kbit/s",
  "format.videoBitrate": "Vidéo {value} kbit/s",
  "format.qualityUnknown": "Qualité inconnue",
  "format.sizeUnknown": "Taille inconnue",
  "format.units": "o|Kio|Mio|Gio",

  "output.legend": "Choix de sortie",
  "output.help":
    "Choisissez une sortie prévue. Rien n’est encore téléchargé ni converti.",
  "output.unavailable":
    "Choix de sortie indisponibles. Analysez de nouveau le média.",
  "output.choiceUnavailable": "Cette sortie est indisponible.",
  "output.selected": "Sortie choisie : {summary}",
  "output.alternatives":
    "Si les premiers formats sources ne sont plus proposés, ces alternatives sont essayées dans l’ordre :",
  "output.sizeNote":
    "La taille finale reste inconnue jusqu’à la fin du traitement. Les tailles sources estimées figurent dans le tableau des formats.",
  "profile.best_video": "Vidéo originale — meilleure disponible",
  "profile.source_audio": "Audio source — codec d’origine",
  "profile.mp3_audio": "Audio MP3",
  "profile.wav_audio": "Audio WAV",
  "summary.videoAudio": "Vidéo + audio",
  "summary.videoOnly": "Vidéo seule — sans son",
  "summary.audioOnly": "Audio seul",
  "summary.containerUnknown": "Conteneur source inconnu",
  "processing.direct":
    "Source directe : conteneur et codecs d’origine. Aucune conversion.",
  "processing.merge":
    "Fusion FFmpeg en MKV : codecs vidéo et audio d’origine, sans réencodage.",
  "processing.extract":
    "Extraction audio FFmpeg : vidéo retirée, codec audio d’origine conservé.",
  "processing.mp3":
    "Sortie MP3 FFmpeg. Le réencodage entraîne une perte ; une source MP3 existante peut être réutilisée.",
  "processing.wav":
    "Sortie WAV FFmpeg. Décoder un audio compressé ne restaure pas les détails perdus ; le fichier peut être beaucoup plus lourd.",

  "download.heading": "Dernier téléchargement",
  "download.phase.preparing": "Préparation du téléchargement",
  "download.phase.queued": "En attente dans la file",
  "download.phase.downloading": "Téléchargement",
  "download.phase.post_processing": "Traitement de la sortie",
  "download.phase.completed": "Téléchargement terminé",
  "download.phase.failed": "Échec du téléchargement",
  "download.phase.cancelled": "Téléchargement annulé",
  "download.cancelled":
    "Le téléchargement a été arrêté. Aucun fichier n’a été publié et les fichiers existants n’ont pas été modifiés.",
  "download.cancel": "Annuler le téléchargement",
  "download.cancelling": "Annulation…",
  "download.progress.label": "Progression du téléchargement",
  "download.progress.waiting": "En attente des données de transfert…",
  "download.progress.ofTotal": "{done} sur {total} ({percent})",
  "download.progress.ofEstimate": "{done} sur environ {total}",
  "download.progress.unknownTotal": "{done} reçus, taille totale inconnue",
  "download.progress.speed": "{value}/s",
  "download.progress.eta": "environ {value} restantes",
  "download.progress.stream": "Flux {current} sur {total}",
  "download.preparing":
    "Nouvelle vérification du média, de la sortie choisie et de la destination.",
  "download.queued": "Démarre automatiquement dès qu’un emplacement se libère.",
  "download.postProcessing":
    "Traitement et publication sécurisée du fichier en cours.",
  "download.failed":
    "Le téléchargement a échoué. Vérifiez la destination et les outils, puis réessayez.",
  "download.note":
    "Jusqu’à {limit} téléchargements simultanés ; les autres attendent leur tour. Cette session conserve les téléchargements récents ; fermer l’application interrompt le travail en cours.",
  "download.openSettings": "Ouvrir les paramètres",
  "download.retry": "Réessayer",
  "download.retrying": "Nouvelle tentative…",
  "download.error.refresh":
    "Impossible d’actualiser la file de téléchargement. Vérifiez la connexion à l’application de bureau ; les mises à jour reprendront automatiquement.",
  "download.error.cancel":
    "Impossible d’annuler le téléchargement. Vérifiez son état et réessayez.",
  "download.error.start":
    "Impossible de lancer le téléchargement. Vérifiez la sortie choisie, la destination et les outils dans les paramètres, puis réessayez.",
  "download.error.busy":
    "La file de téléchargement est pleine. Attendez la fin d’un téléchargement ou annulez-en un, puis réessayez.",
  "download.error.retry":
    "Impossible de relancer le téléchargement. Vérifiez qu’il figure toujours dans la liste, puis réessayez.",
  "download.error.connect":
    "Impossible de charger la file de téléchargement. Rouvrez « Téléchargements » ou redémarrez l’application.",

  "destination.heading": "Destination des téléchargements",
  "destination.help":
    "Le dossier Téléchargements est utilisé par défaut. Choisissez un autre dossier pour le mémoriser.",
  "destination.none": "Aucun dossier de destination trouvé",
  "destination.default": "Dossier Téléchargements par défaut",
  "destination.saved": "Destination enregistrée",
  "destination.ready": "Prêt",
  "destination.free": "{amount} Gio disponibles",
  "destination.checking": "Vérification de la destination…",
  "destination.choose": "Choisir un dossier",
  "destination.check": "Vérifier la destination",
  "destination.reset": "Utiliser Téléchargements",
  "destination.note":
    "L’espace libre est revérifié avant l’écriture. Les tailles estimées peuvent être incomplètes. Un dossier enregistré introuvable doit être restauré ou changé. Choisir un dossier ne lance aucun téléchargement.",
  "destination.error.fallback":
    "Impossible de vérifier la destination. Ouvrez l’application de bureau et réessayez.",

  "deps.heading": "Outils média",
  "deps.checking": "Vérification des outils…",
  "deps.checkAgain": "Vérifier à nouveau",
  "deps.requirements":
    "Requis : yt-dlp ≥ 2024.01.01, FFmpeg et ffprobe ≥ 6.0 (versions numérotées). Les plateformes JavaScript comme YouTube nécessitent aussi EJS et un runtime : Deno ≥ 2.3 (recommandé) ou Node ≥ 22. Une alternative indisponible ne bloque pas l’analyse.",
  "deps.checkingTools": "Vérification des outils locaux…",
  "deps.caption": "Disponibilité des outils locaux",
  "deps.colTool": "Outil",
  "deps.colStatus": "État",
  "deps.colVersion": "Version",
  "deps.available": "Disponible",
  "deps.unavailable": "Indisponible",
  "deps.notDetected": "Non détecté",
  "deps.installFallback": "Installez l’outil puis vérifiez à nouveau.",
  "deps.install.before": "Installez",
  "deps.install.and": "et un",
  "deps.install.ffmpeg": "paquet FFmpeg",
  "deps.install.after":
    "contenant ffmpeg et ffprobe. Sous Windows, ajoutez leurs dossiers au PATH et redémarrez l’application, ou configurez des chemins absolus comme indiqué dans le README. Rien n’est téléchargé automatiquement. Pour les médias JavaScript, installez Deno ou Node et le solveur EJS correspondant ; les exécutables officiels de yt-dlp incluent EJS. pnpm n’est qu’un outil de développement.",
  "deps.helpError":
    "Impossible d’ouvrir le guide d’installation. Consultez le README.",
  "deps.empty":
    "Aucune information sur les outils. Sélectionnez « Vérifier à nouveau ».",
  "deps.error":
    "Impossible de vérifier les outils. Ouvrez l’application de bureau et réessayez.",

  "previewError.invalid_url.title": "Vérifiez l’URL du média",
  "previewError.invalid_url.message":
    "Saisissez une seule URL HTTP ou HTTPS publique, sans identifiants ni adresse locale/privée.",
  "previewError.missing_yt_dlp.title": "yt-dlp est introuvable",
  "previewError.missing_yt_dlp.message":
    "Installez une version récente de yt-dlp, vérifiez sa disponibilité dans les paramètres, puis réessayez.",
  "previewError.invalid_configuration.title":
    "Vérifiez la configuration de yt-dlp",
  "previewError.invalid_configuration.message":
    "Ouvrez les paramètres et vérifiez le chemin configuré. Il doit désigner un exécutable yt-dlp natif.",
  "previewError.permission_denied.title": "yt-dlp ne peut pas s’exécuter",
  "previewError.permission_denied.message":
    "Vérifiez les permissions de l’exécutable et la configuration de yt-dlp dans les paramètres, puis réessayez.",
  "previewError.timeout.title": "Délai d’analyse dépassé",
  "previewError.timeout.message":
    "La récupération des métadonnées a pris trop de temps. Vérifiez votre connexion et réessayez, ou choisissez une autre URL publique.",
  "previewError.output_limit.title": "Trop de métadonnées renvoyées",
  "previewError.output_limit.message":
    "Choisissez l’URL d’un seul média et mettez yt-dlp à jour avant de réessayer.",
  "previewError.unsupported_content.title": "Média indisponible",
  "previewError.unsupported_content.message":
    "Ce média ou cette URL n’est pas pris en charge ou n’est pas disponible. Vérifiez le lien et choisissez un média public unique.",
  "previewError.authentication_required.title": "Ce média exige un accès",
  "previewError.authentication_required.message":
    "Choisissez une URL de média publique. La connexion, les cookies et les médias privés ne sont pas pris en charge.",
  "previewError.runtime_required.title": "Runtime JavaScript requis",
  "previewError.runtime_required.message":
    "Installez Deno ≥ 2.3 (recommandé) ou Node ≥ 22, ajoutez son dossier au PATH et redémarrez l’application. Vous pouvez aussi configurer un chemin absolu ; voir le README. pnpm n’est pas nécessaire.",
  "previewError.runtime_unsupported.title":
    "Runtime JavaScript indisponible ou non pris en charge",
  "previewError.runtime_unsupported.message":
    "Installez une version stable de Deno ≥ 2.3 ou Node ≥ 22. Vérifiez les permissions et le PATH dans les paramètres, puis redémarrez l’application et réessayez.",
  "previewError.runtime_invalid_configuration.title":
    "Vérifiez la configuration du runtime JavaScript",
  "previewError.runtime_invalid_configuration.message":
    "Corrigez MEDIA_DOWNLOADER_DENO_PATH ou MEDIA_DOWNLOADER_NODE_PATH : utilisez le chemin absolu d’un exécutable natif, sans guillemets ni script. Vérifiez l’accès au fichier ou supprimez la variable, puis redémarrez l’application.",
  "previewError.ejs_required.title": "Solveur EJS requis",
  "previewError.ejs_required.message":
    "Installez ou mettez à jour l’exécutable officiel de yt-dlp (EJS inclus), ou le paquet Python yt-dlp[default] correspondant. EJS est distinct de Deno/Node. Aucun composant distant n’est téléchargé ; voir le README.",
  "previewError.network_error.title": "Impossible de joindre le média",
  "previewError.network_error.message":
    "Vérifiez votre connexion et réessayez. Le site peut être temporairement indisponible.",
  "previewError.extraction_failed.title": "Impossible d’analyser ce média",
  "previewError.extraction_failed.message":
    "Vérifiez que le lien est public et pris en charge, mettez yt-dlp à jour, puis réessayez.",
  "previewError.invalid_metadata.title": "Métadonnées inattendues",
  "previewError.invalid_metadata.message":
    "L’outil a renvoyé une réponse illisible. Mettez yt-dlp à jour et réessayez.",
  "previewError.ipc_unavailable.title":
    "Connexion à l’application de bureau indisponible",
  "previewError.ipc_unavailable.message":
    "Impossible de contacter le backend. Ouvrez l’application de bureau Tauri et réessayez.",
};

/**
 * French versions of fixed messages produced by Rust, keyed by
 * `<domain>.<code>`. English keeps Rust's original text. Unknown codes fall
 * back to the Rust message, so a new backend code never shows a blank.
 */
export const frBackend: Record<string, string> = {
  "plan.no_formats": "Aucun format source n’est disponible pour ce média.",
  "plan.live_unsupported":
    "Les directs, diffusions à venir ou en cours de traitement ne sont pas pris en charge. Réessayez quand un enregistrement est disponible.",
  "plan.drm_unsupported":
    "Les médias protégés par DRM ne sont pas pris en charge.",
  "plan.invalid_formats":
    "Les identifiants de source sont dangereux ou ambigus. Analysez de nouveau le média ou choisissez une autre source.",
  "plan.unknown_streams":
    "Les informations de flux sont incomplètes. L’audio ou la vidéo ne peuvent pas être confirmés pour une sortie sûre.",
  "plan.no_video":
    "Aucun flux vidéo confirmé. Choisissez plutôt une sortie audio.",
  "plan.no_audio":
    "Aucun flux audio confirmé. Un média vidéo seule ne peut pas produire d’audio.",
  "plan.processing_required":
    "Cette sortie nécessite FFmpeg et ffprobe compatibles. Vérifiez les deux outils dans les paramètres et analysez de nouveau. Les sorties directes restent utilisables.",
  "plan.unsupported_codecs":
    "Le conteneur ou le codec source est inconnu ou non pris en charge pour ce profil. Choisissez plutôt une sortie directe.",
  "plan.encoder_unavailable":
    "L’encodeur audio requis n’a pas pu être vérifié dans FFmpeg. Installez une version adaptée de FFmpeg et analysez de nouveau.",
  "plan.notice.combined_fallback":
    "Les flux séparés ne peuvent pas être fusionnés avec les outils ou codecs actuels. Une source combinée est utilisée ; sa qualité peut être inférieure.",

  "download.busy":
    "La file de téléchargement est pleine. Attendez la fin d’un téléchargement ou annulez-en un, puis réessayez.",
  "download.not_found":
    "Ce téléchargement n’est plus disponible dans cette session.",
  "download.not_retryable":
    "Seul un téléchargement échoué ou annulé peut être relancé.",
  "download.invalid_url":
    "Saisissez une URL HTTP ou HTTPS publique, sans identifiants ni adresse privée.",
  "download.analysis_failed":
    "Impossible de revalider le média. Vérifiez vos outils dans les paramètres et analysez de nouveau l’URL publique.",
  "download.invalid_selection":
    "Cette sortie n’est plus disponible. Analysez de nouveau le média et choisissez une sortie prise en charge.",
  "download.unavailable_tools":
    "Vérifiez yt-dlp, FFmpeg, ffprobe et le runtime dans les paramètres. Pour le traitement, FFmpeg et ffprobe doivent se trouver dans le même dossier.",
  "download.destination_unavailable":
    "La destination enregistrée est inutilisable. Vérifiez le dossier et l’espace disponible dans les paramètres, puis réessayez.",
  "download.process_failed":
    "yt-dlp ou FFmpeg a échoué. Vérifiez votre réseau et vos outils, puis réessayez. Aucun fichier terminé n’a été publié.",
  "download.timeout":
    "Le téléchargement a dépassé la limite de deux heures. Essayez un média plus court ou une connexion plus rapide.",
  "download.output_limit":
    "L’outil a produit une sortie excessive. Mettez yt-dlp à jour et utilisez l’URL d’un seul média.",
  "download.invalid_output":
    "L’outil n’a pas produit un seul fichier valide correspondant au conteneur choisi.",
  "download.write_failed":
    "Impossible de publier le fichier terminé. Vérifiez les permissions de la destination et l’espace disque, puis réessayez.",
  "download.cancelled":
    "Le téléchargement a été annulé. Aucun fichier n’a été publié.",

  "destination.missing":
    "Le dossier de destination n’existe plus. Choisissez un autre dossier ou restaurez-le, puis vérifiez à nouveau.",
  "destination.not_directory":
    "La destination n’est pas un dossier. Choisissez un autre dossier.",
  "destination.permission_denied":
    "Impossible d’écrire dans la destination. Choisissez un dossier accessible en écriture ou corrigez ses permissions, puis vérifiez à nouveau.",
  "destination.no_space":
    "La destination n’a plus d’espace disque disponible. Libérez de l’espace ou choisissez un autre dossier.",
  "destination.space_check_failed":
    "Impossible de vérifier l’espace disponible. Reconnectez le disque ou choisissez un autre dossier.",
  "destination.invalid_path":
    "Impossible de résoudre la destination de façon sûre. Choisissez un dossier local existant.",
  "destination.preference_error":
    "Impossible de lire ou d’enregistrer la préférence de destination. Vérifiez les permissions du dossier de configuration, choisissez de nouveau ou utilisez Téléchargements.",
  "destination.busy":
    "Une sélection de dossier est déjà en cours. Terminez ou annulez d’abord la boîte de dialogue.",
  "destination.invalid_extension": "L’extension de sortie est invalide.",
  "destination.collision_limit":
    "Trop de fichiers portent ce nom. Choisissez un autre titre ou une autre destination.",
  "destination.io_error":
    "Impossible de préparer la destination. Reconnectez le disque, vérifiez ses permissions et réessayez.",
  "dependency.not_found": "Exécutable introuvable.",
  "dependency.permission_denied":
    "L’exécutable ne peut pas être lancé (permission refusée).",
  "dependency.spawn_failed": "L’exécutable n’a pas pu être lancé.",
  "dependency.timeout": "La vérification de version a pris trop de temps.",
  "dependency.output_limit":
    "La vérification de version a produit une sortie excessive.",
  "dependency.non_zero_exit": "La vérification de version a échoué.",
  "dependency.invalid_output": "La version n’a pas pu être lue.",
  "dependency.unsupported_version":
    "Version trop ancienne ou non prise en charge.",
  "dependency.invalid_configuration":
    "La variable de chemin doit désigner un fichier exécutable par un chemin absolu, sans guillemets ; les scripts .bat/.cmd ne sont pas pris en charge.",
  "dependency.suffix":
    "Installez {requirement} et ajoutez son dossier au PATH, ou définissez {env} avec le chemin absolu de l’exécutable, puis redémarrez l’application et vérifiez à nouveau.",

  "destination.warning.low_space":
    "Moins de 64 Mio disponibles. Libérez de l’espace avant de télécharger. Les tailles estimées peuvent être incomplètes.",
};
