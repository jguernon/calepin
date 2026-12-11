#!/usr/bin/env python3
"""demo.py fr|en OUTDIR : builds a made-up Calepin data folder (calepin.db + images/) for the Play screenshots."""
import sys, os, sqlite3, json, hashlib, uuid, datetime, math

lang, out = sys.argv[1], sys.argv[2]
os.makedirs(os.path.join(out, "images"), exist_ok=True)
db = os.path.join(out, "calepin.db")
if os.path.exists(db): os.remove(db)
c = sqlite3.connect(db)
c.executescript("""
CREATE TABLE notes(id TEXT PRIMARY KEY, title TEXT NOT NULL DEFAULT '', body TEXT NOT NULL DEFAULT '', folder TEXT NOT NULL DEFAULT '',
 created INTEGER NOT NULL, modified INTEGER NOT NULL, deleted INTEGER NOT NULL DEFAULT 0, pinned INTEGER NOT NULL DEFAULT 0,
 source TEXT NOT NULL DEFAULT '', secrets TEXT NOT NULL DEFAULT '{}', rev INTEGER NOT NULL DEFAULT 0);
CREATE INDEX notes_modified ON notes(modified);
CREATE TABLE images(id TEXT PRIMARY KEY, note_id TEXT NOT NULL, created INTEGER NOT NULL, modified INTEGER NOT NULL,
 deleted INTEGER NOT NULL DEFAULT 0, strokes TEXT NOT NULL DEFAULT '[]', words TEXT NOT NULL DEFAULT '[]', rev INTEGER NOT NULL DEFAULT 0);
CREATE INDEX images_note ON images(note_id);
CREATE TABLE meta(key TEXT PRIMARY KEY, value TEXT NOT NULL);
PRAGMA user_version=1;
""")
def fp(v): return hashlib.sha256(v.encode()).hexdigest()[:16]
now = datetime.datetime(2026, 12, 11, 9, 41)
def ms(days, h=10, m=0):
    d = (now - datetime.timedelta(days=days)).replace(hour=h, minute=m)
    return int(d.timestamp() * 1000)

# The "photo": an AI-generated lake sunset (no real person), coucher-lac.png next to this script.
import shutil
img_id = str(uuid.uuid4())
src = os.path.join(os.path.dirname(os.path.abspath(__file__)), "coucher-lac.png")
for suffix in (".orig.png", ".png"):
    shutil.copyfile(src, os.path.join(out, "images", img_id + suffix))

if lang == "fr":
    pw, user = "Bl3uet-Mtl!2026", "camille.tremblay"
    notes = [
        ("Épicerie", "Maison", 1, 0, "- [ ] Lait 2 %\n- [ ] Pain de ménage\n- [x] Œufs\n- [ ] Sirop d'érable\n- [ ] Pommes Cortland\n- [x] Café\n\n#maison"),
        ("Party de Noël", "Famille", 1, 0, "Chez nous le 20 décembre, 17 h.\n\n- [ ] Réserver la salle du sous-sol demain\n- [ ] Acheter les cadeaux de l'échange vendredi\n- [x] Inviter la gang\n- [ ] Commander la bûche le 18 décembre\n- [ ] Tourtière et ragoût de boulettes\n\n#famille #fêtes"),
        ("Rénos de la cuisine", "Maison/Rénos", 0, 1, "Soumissions reçues :\n• Armoires Laval : 14 200 $\n• Ébénisterie Gagnon : 12 850 $\n\n- [ ] Rappeler M. Gagnon lundi 10 h\n- [ ] Choisir le comptoir (quartz blanc?)\n- [x] Mesurer le mur du fond\n\n#maison #rénos"),
        ("Wi-Fi du chalet", "Chalet", 0, 2, "Réseau : Chalet-Lac-Noir\nUtilisateur : " + user + "\nMot de passe : " + pw + "\n\nLe routeur est dans le garde-robe de l'entrée.\n\n#chalet"),
        ("Coucher de soleil au lac", "Chalet", 0, 3, "Samedi soir, du quai, avec le canot rouge de Ti-Guy.\n\nLe lac était calme comme un miroir. On a mangé sur la galerie, puis on est descendus voir le soleil se coucher derrière la montagne.\n\nLa prochaine fois, apporter le trépied (et du chasse-moustiques!).\n\nOn retourne en février pour la pêche blanche.\n\n#chalet #photos\n![photo](calepin:" + img_id + ")\n"),
        ("Idées de livres", "Lectures", 0, 4, "- [ ] Kukum, Michel Jean\n- [x] Le Survenant\n- [ ] Les Filles de Caleb\n- [ ] Nikolski, Nicolas Dickner\n\n#lectures"),
        ("Réunion d'équipe", "Travail", 0, 5, "Points :\n1. Lancement de la version 2\n2. Budget 2027\n3. Vacances des Fêtes\n\n- [ ] Envoyer le compte rendu à Marie-Ève demain 9 h\n- [ ] Préparer la démo pour jeudi\n\n#travail"),
        ("Recette : pouding chômeur", "Cuisine", 0, 8, "1 tasse de cassonade, 2 tasses d'eau bouillante, 1 c. à soupe de beurre.\nPâte : 1 tasse de farine, ½ tasse de sucre, 1 œuf, ½ tasse de lait.\n\n350 °F, 35 minutes.\n\n#cuisine"),
        ("Pneus d'hiver", "Auto", 0, 12, "- [x] Prendre rendez-vous au garage\n- [x] Pose des pneus\n\nProchain changement d'huile à 85 000 km.\n\n#auto"),
    ]
else:
    pw, user = "Bl3uberry-Lake!26", "camille.tremblay"
    notes = [
        ("Groceries", "Home", 1, 0, "- [ ] Milk\n- [ ] Sourdough bread\n- [x] Eggs\n- [ ] Maple syrup\n- [ ] Apples\n- [x] Coffee\n\n#home"),
        ("Holiday party", "Family", 1, 0, "At our place on December 20, 5pm.\n\n- [ ] Book the basement room tomorrow\n- [ ] Buy the gift exchange presents friday\n- [x] Invite everyone\n- [ ] Order the yule log Dec 18\n- [ ] Meat pie and stew\n\n#family #holidays"),
        ("Kitchen renovation", "Home/Renovation", 0, 1, "Quotes received:\n• Laval Cabinets: $14,200\n• Gagnon Woodwork: $12,850\n\n- [ ] Call Mr. Gagnon back monday 10am\n- [ ] Pick the countertop (white quartz?)\n- [x] Measure the back wall\n\n#home #renovation"),
        ("Cabin Wi-Fi", "Cabin", 0, 2, "Network: Cabin-Black-Lake\nUsername: " + user + "\nPassword: " + pw + "\n\nThe router is in the hall closet.\n\n#cabin"),
        ("Sunset at the lake", "Cabin", 0, 3, "Saturday evening, from the dock, with Guy's red canoe.\n\nThe lake was as calm as a mirror. We ate on the porch, then walked down to watch the sun set behind the mountain.\n\nNext time, bring the tripod (and bug spray!).\n\nGoing back in February for ice fishing.\n\n#cabin #photos\n![photo](calepin:" + img_id + ")\n"),
        ("Books to read", "Reading", 0, 4, "- [ ] Kukum, Michel Jean\n- [x] The Outlander\n- [ ] Nikolski, Nicolas Dickner\n- [ ] Ru, Kim Thúy\n\n#reading"),
        ("Team meeting", "Work", 0, 5, "Agenda:\n1. Version 2 launch\n2. 2027 budget\n3. Holiday schedule\n\n- [ ] Send the minutes to Marie tomorrow 9am\n- [ ] Prepare the demo for thursday\n\n#work"),
        ("Recipe: maple pudding", "Cooking", 0, 8, "1 cup brown sugar, 2 cups boiling water, 1 tbsp butter.\nBatter: 1 cup flour, ½ cup sugar, 1 egg, ½ cup milk.\n\n350 °F, 35 minutes.\n\n#cooking"),
        ("Winter tires", "Car", 0, 12, "- [x] Book the garage\n- [x] Tires on\n\nNext oil change at 85,000 km.\n\n#car"),
    ]
rev = 0
for i, (title, folder, pinned, days, body) in enumerate(notes):
    rev += 1
    nid = str(uuid.uuid4())
    if "calepin:" + img_id in body:
        img_note = nid
    sec = {"yes": [fp(pw)] if pw in body else [], "no": []}
    c.execute("insert into notes values(?,?,?,?,?,?,0,?,'',?,?)",
              (nid, title, body, folder, ms(days + 2, 9), ms(days, 18 - i, 5 * i), pinned, json.dumps(sec), rev))
rev += 1
c.execute("insert into images values(?,?,?,?,0,'[]',?,?)", (img_id, img_note, ms(3, 19), ms(3, 19),
          json.dumps(["lac", "coucher de soleil"] if lang == "fr" else ["lake", "sunset"]), rev))
c.execute("insert into meta values('rev',?)", (str(rev),))
c.execute("insert into meta values('device_id','d3m0d3m0d3m0')")
c.commit()
print("ok", db)
