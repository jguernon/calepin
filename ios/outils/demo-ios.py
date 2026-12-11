#!/usr/bin/env python3
"""demo-ios.py fr|en OUTDIR : the App Store screenshots' made-up data.

Android's demo (android/play/captures/outils/demo.py: 9 notes around
December 11, 2026, a fake Wi-Fi password, an AI-generated lake picture), plus
older notes spread over the past year so the timeline and its month scrubber
have something to scroll through. Everything is invented (Québec French).
"""
import datetime, json, os, sqlite3, subprocess, sys, uuid

lang, out = sys.argv[1], sys.argv[2]
ici = os.path.dirname(os.path.abspath(__file__))
demo = os.path.join(ici, "..", "..", "android", "play", "captures", "outils", "demo.py")
subprocess.run([sys.executable, "-I", demo, lang, out], check=True)

FR = [
    ("Camping au parc de la Mauricie", "Vacances", "- [x] Réserver l'emplacement\n- [x] Acheter du gaz pour le réchaud\n- [x] Chasse-moustiques\n\n#vacances"),
    ("Cabane à sucre", "Famille", "Chez Constantin avec les cousins. Tire sur la neige!\n\n#famille"),
    ("Jardin", "Maison", "Tomates cerises, basilic, concombres.\nArroser le soir.\n\n#jardin"),
    ("Déménagement de Julie", "Famille", "- [x] Louer le camion\n- [x] Boîtes\n\nSamedi 8 h, rue Saint-Denis.\n\n#famille"),
    ("Recette : soupe aux pois", "Cuisine", "Pois jaunes, jambon, oignon, carottes.\nMijoter 3 h.\n\n#cuisine"),
    ("Idées cadeaux", "Famille", "- [x] Livre pour papa\n- [x] Mitaines pour Léa\n\n#fêtes"),
    ("Formation Excel", "Travail", "Tableaux croisés dynamiques, RECHERCHEX.\n\n#travail"),
    ("Pédalo au lac", "Chalet", "Ti-Guy a encore viré de bord. Fou rire général.\n\n#chalet"),
    ("Liste de musique pour le party", "Musique", "Les Cowboys Fringants, Harmonium, Beau Dommage, Charlotte Cardin.\n\n#musique"),
    ("Rendez-vous chez le vétérinaire", "Animaux", "Vaccins de Pistache. Prochain rappel dans un an.\n\n#animaux"),
    ("Budget des vacances", "Vacances", "Essence : 220 $\nChalet : 900 $\nÉpicerie : 300 $\n\n#vacances"),
    ("Festival d'été", "Sorties", "Billets pour le vendredi et le samedi.\n\n#sorties"),
    ("Pommes à Rougemont", "Sorties", "Cortland et McIntosh. Tarte aux pommes dimanche.\n\n#sorties"),
    ("Halloween", "Famille", "Costume de Léa : un homard. Bonbons achetés.\n\n#famille"),
    ("Rénos : salle de bain", "Maison/Rénos", "Céramique choisie. Plombier le 3.\n\n#rénos"),
    ("Lectures de l'été", "Lectures", "- [x] La femme qui fuit\n- [x] Le plongeur\n\n#lectures"),
]
EN = [
    ("Camping at La Mauricie", "Vacation", "- [x] Book the campsite\n- [x] Fuel for the stove\n- [x] Bug spray\n\n#vacation"),
    ("Sugar shack", "Family", "With the cousins. Maple taffy on snow!\n\n#family"),
    ("Garden", "Home", "Cherry tomatoes, basil, cucumbers.\nWater in the evening.\n\n#garden"),
    ("Julie's move", "Family", "- [x] Rent the truck\n- [x] Boxes\n\nSaturday 8am, Saint-Denis street.\n\n#family"),
    ("Recipe: pea soup", "Cooking", "Yellow peas, ham, onion, carrots.\nSimmer 3 hours.\n\n#cooking"),
    ("Gift ideas", "Family", "- [x] Book for dad\n- [x] Mittens for Lea\n\n#holidays"),
    ("Spreadsheet training", "Work", "Pivot tables, lookups.\n\n#work"),
    ("Pedal boat on the lake", "Cabin", "Guy tipped over again. Everyone laughed.\n\n#cabin"),
    ("Party playlist", "Music", "Folk, rock and a bit of disco.\n\n#music"),
    ("Vet appointment", "Pets", "Pistachio's shots. Next reminder in a year.\n\n#pets"),
    ("Vacation budget", "Vacation", "Gas: $220\nCabin: $900\nGroceries: $300\n\n#vacation"),
    ("Summer festival", "Outings", "Tickets for Friday and Saturday.\n\n#outings"),
    ("Apple picking", "Outings", "Cortland and McIntosh. Apple pie on Sunday.\n\n#outings"),
    ("Halloween", "Family", "Lea's costume: a lobster. Candy bought.\n\n#family"),
    ("Renovation: bathroom", "Home/Renovation", "Tiles picked. Plumber on the 3rd.\n\n#renovation"),
    ("Summer reading", "Reading", "- [x] Two novels by the lake\n- [x] One cookbook\n\n#reading"),
]

c = sqlite3.connect(os.path.join(out, "calepin.db"))
rev = int(c.execute("select value from meta where key='rev'").fetchone()[0])
debut = datetime.datetime(2026, 11, 20, 19, 30)
for i, (titre, dossier, corps) in enumerate(FR if lang == "fr" else EN):
    # One or two notes a month, back to the fall of 2025.
    d = debut - datetime.timedelta(days=24 * i + 3 * (i % 3), hours=5 * (i % 4))
    ms = int(d.timestamp() * 1000)
    rev += 1
    c.execute("insert into notes values(?,?,?,?,?,?,0,0,'',?,?)",
              (str(uuid.uuid4()), titre, corps, dossier, ms, ms, json.dumps({"yes": [], "no": []}), rev))
c.execute("update meta set value=? where key='rev'", (str(rev),))
c.execute("insert or replace into meta values('bienvenue','1')")
c.commit()
print("ok +", len(FR), "notes plus anciennes")
