# Copies partagées de Calepin

Dans le menu « … » d’une note, choisir **Partager**, puis **Visionner** ou **Collaborer**. Le titre et le texte sont copiés sur calepinnote.net. Les images et les données de synchronisation restent en dehors de la copie. Vérifier le texte et retirer les informations confidentielles avant l’envoi.

Chaque création produit une copie indépendante. **Notes partagées** garde les liens créés et reçus. La synchronisation privée transmet le nom de partage, les liens et les clés d’accès aux appareils du même coffre, y compris les droits de propriétaire. Ne jumeler que des appareils de confiance. « Actualiser depuis ma note » remplace le titre et le texte de la copie sans toucher aux ajouts. Les ajouts restent dans la copie. Pour les effacer ou supprimer la copie du serveur, utiliser un des appareils du propriétaire avant de désinstaller Calepin. Le lien peut être retransmis. Les noms sont déclaratifs.

## Service

Le service Python utilise SQLite dans le répertoire privé de systemd. Caddy termine HTTPS. Le texte est lisible par le serveur. Les secrets aléatoires pour le propriétaire et les invités sont distincts. Seul le secret d’invitation figure dans le fragment du lien. Le serveur stocke des empreintes et autorise les opérations selon la clé fournie. Le bouton web « Ouvrir dans Calepin » utilise le protocole calepin. Les liens HTTPS mobiles utilisent les fichiers dans web/.well-known.

Sur un serveur dédié avec Caddy et Python 3, vérifier la configuration du site principal dans Caddyfile avant de lancer `bash partage/deploy.sh destination-ssh`. Les téléchargements et Flatpak sont déployés séparément. Pour exécuter les tests locaux, lancer `python3 -B -m unittest discover -s partage`. La variable CALEPIN_TEST_LIVE=1 crée des notes fictives sur le service public et les retire après chaque test.
