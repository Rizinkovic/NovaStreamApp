//! English / French strings.

use crate::settings::Lang;

pub fn tr(l: Lang, k: &'static str) -> &'static str {
    let (en, fr) = match k {
        "nav_download" => ("Download", "Télécharger"),
        "nav_library" => ("Library", "Bibliothèque"),
        "nav_settings" => ("Settings", "Paramètres"),
        "nav_about" => ("About", "À propos"),
        "made_by" => ("Made by Rizinkovic", "Fait par Rizinkovic"),
        "hero" => ("What do you want to save?", "Que voulez-vous enregistrer ?"),
        "hero_sub" => (
            "Paste a video or playlist link and press download.",
            "Collez un lien de vidéo ou de playlist puis lancez le téléchargement.",
        ),
        "url_hint" => ("https://youtube.com/watch?v=...", "https://youtube.com/watch?v=..."),
        "mode_video" => ("Video", "Vidéo"),
        "mode_audio" => ("Audio (MP3)", "Audio (MP3)"),
        "quality" => ("Quality", "Qualité"),
        "playlist" => ("Download entire playlist", "Télécharger toute la playlist"),
        "playlist_hint" => (
            "Each item is saved in its own numbered folder.",
            "Chaque élément est rangé dans un dossier numéroté.",
        ),
        "subtitles" => ("Subtitles", "Sous-titres"),
        "sub_en" => ("English", "Anglais"),
        "sub_fr" => ("French", "Français"),
        "dl_btn" => ("Download now", "Télécharger"),
        "cancel_btn" => ("Cancel", "Annuler"),
        "ready" => ("Ready", "Prêt"),
        "starting" => ("Starting…", "Démarrage…"),
        "retrying" => ("Trying another route…", "Essai d'une autre méthode…"),
        "downloading" => ("Downloading", "Téléchargement"),
        "finalizing" => ("Finalizing…", "Finalisation…"),
        "done" => ("Done", "Terminé"),
        "error" => ("Error", "Erreur"),
        "cancelled" => ("Cancelled", "Annulé"),
        "speed" => ("Speed", "Vitesse"),
        "eta" => ("ETA", "Restant"),
        "item" => ("Item", "Élément"),
        "details" => ("Details", "Détails"),
        "log_success" => ("Download complete!", "Téléchargement terminé !"),
        "log_url_bad" => (
            "Invalid or unsafe URL. Only http/https links are accepted.",
            "URL invalide ou dangereuse. Seuls les liens http/https sont acceptés.",
        ),
        "log_bot" => (
            "YouTube is asking this network to verify it is not a bot. Open Settings → Advanced and pick the browser where you are signed in to YouTube, then try again.",
            "YouTube demande de vérifier que ce réseau n'est pas un robot. Ouvrez Paramètres → Avancé et choisissez le navigateur où vous êtes connecté à YouTube, puis réessayez.",
        ),
        "log_engine_missing" => (
            "Download engine (yt-dlp) not found. Reinstall NovaStream Pro.",
            "Moteur de téléchargement (yt-dlp) introuvable. Réinstallez NovaStream Pro.",
        ),
        "folder" => ("Folder", "Dossier"),
        "choose_folder" => ("Choose folder", "Choisir un dossier"),
        "open_folder" => ("Open folder", "Ouvrir le dossier"),
        "appearance" => ("Appearance", "Apparence"),
        "theme" => ("Theme", "Thème"),
        "theme_dark" => ("Dark", "Sombre"),
        "theme_light" => ("Light", "Clair"),
        "palette" => ("Color palette", "Palette de couleurs"),
        "pal_blue" => ("Blue", "Bleu"),
        "pal_green" => ("Green", "Vert"),
        "pal_pink" => ("Pink", "Rose"),
        "pal_orange" => ("Orange", "Orange"),
        "language" => ("Language", "Langue"),
        "audio" => ("Audio", "Audio"),
        "mp3_quality" => ("MP3 quality (kbps)", "Qualité MP3 (kbps)"),
        "behavior" => ("Behavior", "Comportement"),
        "auto_open" => ("Open folder when finished", "Ouvrir le dossier à la fin"),
        "show_speed" => ("Show speed", "Afficher la vitesse"),
        "embed_meta" => ("Embed cover art & tags", "Intégrer pochette et métadonnées"),
        "auto_update" => ("Keep download engine up to date", "Garder le moteur à jour"),
        "advanced" => ("Advanced", "Avancé"),
        "cookies_browser" => ("Borrow session from browser", "Utiliser la session d'un navigateur"),
        "cookies_browser_hint" => (
            "Only used as a last resort when YouTube blocks anonymous downloads.",
            "Utilisé uniquement en dernier recours si YouTube bloque les téléchargements anonymes.",
        ),
        "cookies_file" => ("cookies.txt file (optional)", "Fichier cookies.txt (optionnel)"),
        "none" => ("None", "Aucun"),
        "engine" => ("Download engine", "Moteur de téléchargement"),
        "update_now" => ("Update now", "Mettre à jour"),
        "updating" => ("Updating…", "Mise à jour…"),
        "library_empty" => ("Nothing here yet. Your downloads will appear here.", "Rien ici pour le moment. Vos téléchargements apparaîtront ici."),
        "clear" => ("Clear history", "Effacer l'historique"),
        "show" => ("Show", "Afficher"),
        "about_text" => (
            "NovaStream Pro downloads videos, audio and whole playlists to your computer. Use it only for content you have the right to download.",
            "NovaStream Pro télécharge vidéos, audio et playlists complètes sur votre ordinateur. Utilisez-le uniquement pour du contenu que vous avez le droit de télécharger.",
        ),
        "version" => ("Version", "Version"),
        _ => (k, k),
    };
    if l == Lang::Fr {
        fr
    } else {
        en
    }
}
