package ca.calepin

import android.app.Activity
import android.app.PendingIntent
import android.appwidget.AppWidgetManager
import android.appwidget.AppWidgetProvider
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.net.Uri
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.view.View
import android.widget.RemoteViews
import android.widget.RemoteViewsService
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.toArgb
import ca.calepin.ui.Apparence
import ca.calepin.ui.Boucles
import ca.calepin.ui.P
import ca.calepin.ui.elementsEcheances
import ca.calepin.ui.groupeEcheance
import ca.calepin.ui.iconeBlanche
import java.time.LocalDate
import java.time.LocalDateTime

/**
 * The home screen widgets: a + for a quick note (NoteRapideActivity), the due
 * tasks and the open loops, in the app's theme and language. They read the
 * notes themselves, whether the app runs or not, and are drawn again at every
 * change and every half hour (a task becomes late on its own).
 */
object Widgets {
    private const val DELAI_MS = 400L
    private val principal = Handler(Looper.getMainLooper())
    private var appli: Context? = null
    private val maj = Runnable { appli?.let { toutDessiner(it) } }
    private var magasin: Magasin? = null

    fun initialiser(ctx: Context) {
        appli = ctx.applicationContext
    }

    /** The notes, the theme or the language changed (batched). */
    fun rafraichir() {
        principal.removeCallbacks(maj)
        principal.postDelayed(maj, DELAI_MS)
    }

    private fun toutDessiner(ctx: Context) {
        val g = AppWidgetManager.getInstance(ctx) ?: return
        fun ids(c: Class<*>) = g.getAppWidgetIds(ComponentName(ctx, c))
        dessinerNote(ctx, ids(WidgetNote::class.java))
        dessinerListe(ctx, ids(WidgetEcheances::class.java), boucles = false)
        dessinerListe(ctx, ids(WidgetBoucles::class.java), boucles = true)
    }

    /** The notes, confirmed passwords hidden: anyone can see a home screen. */
    @Synchronized
    fun notes(ctx: Context): List<Note> {
        val notes = if (Depot.pret) Depot.notes else (magasin ?: Magasin(ctx.applicationContext).also { magasin = it }).notes().filterNot { it.archivee() }
        return notes.map { if (it.secretsYes.isEmpty()) it else it.copy(body = Secrets.masquer(it.body, it.secretsYes)) }
    }

    /** The theme and the language, when the app itself isn't running. */
    fun reglages(ctx: Context) {
        if (Depot.pret) return
        Langue.charger(ctx)
        Apparence.charger(ctx)
    }

    private fun ouvrir(ctx: Context, code: Int, i: Intent) =
        PendingIntent.getActivity(ctx, code, i, PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE)

    fun dessinerNote(ctx: Context, ids: IntArray) {
        if (ids.isEmpty()) return
        reglages(ctx)
        val v = RemoteViews(ctx.packageName, R.layout.widget_note_rapide)
        v.setImageViewResource(R.id.icone, if (iconeBlanche(ctx)) R.mipmap.ic_launcher_blanc else R.mipmap.ic_launcher)
        v.setTextViewText(R.id.nom, t("Note rapide"))
        v.setContentDescription(R.id.widget, t("Note rapide"))
        v.setOnClickPendingIntent(R.id.widget, ouvrir(ctx, 1, Intent(ctx, NoteRapideActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)))
        AppWidgetManager.getInstance(ctx).updateAppWidget(ids, v)
    }

    fun dessinerListe(ctx: Context, ids: IntArray, boucles: Boolean) {
        if (ids.isEmpty()) return
        reglages(ctx)
        val n = if (boucles) Boucles.recentes(notes(ctx)).size else elementsEcheances(notes(ctx), LocalDate.now()).count { !it.faite }
        val g = AppWidgetManager.getInstance(ctx)
        for (id in ids) {
            val v = RemoteViews(ctx.packageName, R.layout.widget_liste)
            v.setImageViewResource(R.id.fond, if (P.carre) R.drawable.widget_carre else R.drawable.widget_fond)
            v.teinter(R.id.fond, P.fil)
            v.setImageViewResource(R.id.icone, if (boucles) R.drawable.widget_boucles else R.drawable.widget_calendrier)
            v.teinter(R.id.icone, P.accent)
            v.ecrire(R.id.titre, t(if (boucles) "Boucles ouvertes" else "Échéances"), P.titre)
            v.ecrire(R.id.compte, if (n > 0) n.toString() else "", P.textePale)
            v.ecrire(R.id.vide, t(if (boucles) "Aucune boucle ouverte ces 45 derniers jours." else "Rien à faire. Tes tâches s'affichent ici."), P.textePale)
            v.setEmptyView(R.id.liste, R.id.vide)
            val source = Intent(ctx, WidgetListeService::class.java).putExtra(WidgetListeService.BOUCLES, boucles)
            // Its own address: Android keeps one list per distinct intent.
            source.data = Uri.parse("calepin-widget:$id")
            @Suppress("DEPRECATION")
            v.setRemoteAdapter(R.id.liste, source)
            val ecran = if (boucles) MainActivity.BOUCLES else MainActivity.ECHEANCES
            val app = Intent(ctx, MainActivity::class.java).putExtra(MainActivity.ECRAN, ecran).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
            v.setOnClickPendingIntent(R.id.entete, ouvrir(ctx, if (boucles) 2 else 3, app))
            v.setOnClickPendingIntent(R.id.vide, ouvrir(ctx, if (boucles) 2 else 3, app))
            // Each row completes this one (hence mutable), see WidgetActivity.
            val mutable = if (android.os.Build.VERSION.SDK_INT >= 31) PendingIntent.FLAG_MUTABLE else 0
            v.setPendingIntentTemplate(
                R.id.liste,
                PendingIntent.getActivity(
                    ctx, 4, Intent(ctx, WidgetActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_NO_ANIMATION),
                    PendingIntent.FLAG_UPDATE_CURRENT or mutable,
                ),
            )
            g.updateAppWidget(id, v)
        }
        @Suppress("DEPRECATION")
        g.notifyAppWidgetViewDataChanged(ids, R.id.liste)
    }
}

internal fun RemoteViews.teinter(id: Int, c: Color) = setInt(id, "setColorFilter", c.toArgb())
internal fun RemoteViews.ecrire(id: Int, texte: String, c: Color) {
    setTextViewText(id, texte)
    setTextColor(id, c.toArgb())
}

/** « Note rapide »: the app's icon with a +. */
class WidgetNote : AppWidgetProvider() {
    override fun onUpdate(ctx: Context, g: AppWidgetManager, ids: IntArray) = Widgets.dessinerNote(ctx, ids)
}

/** « Échéances »: the tasks to do, the most urgent first. */
class WidgetEcheances : AppWidgetProvider() {
    override fun onUpdate(ctx: Context, g: AppWidgetManager, ids: IntArray) = Widgets.dessinerListe(ctx, ids, boucles = false)
}

/** « Boucles ouvertes »: what the recent notes promise, await or ask. */
class WidgetBoucles : AppWidgetProvider() {
    override fun onUpdate(ctx: Context, g: AppWidgetManager, ids: IntArray) = Widgets.dessinerListe(ctx, ids, boucles = true)
}

/** The rows of the two list widgets. */
class WidgetListeService : RemoteViewsService() {
    override fun onGetViewFactory(i: Intent): RemoteViewsFactory = Rangees(applicationContext, i.getBooleanExtra(BOUCLES, false))

    companion object {
        const val BOUCLES = "boucles"
    }

    private sealed class Rangee {
        data class Groupe(val titre: String, val couleur: Color) : Rangee()
        data class Ligne(
            val note: String, val ligne: Int, val texte: String, val meta: String, val due: String? = null, val retard: Boolean = false,
        ) : Rangee()
    }

    private class Rangees(private val ctx: Context, private val boucles: Boolean) : RemoteViewsFactory {
        private var rangees = listOf<Rangee>()

        override fun onCreate() {}
        override fun onDestroy() {}

        override fun onDataSetChanged() {
            Widgets.reglages(ctx)
            val notes = Widgets.notes(ctx)
            rangees = (if (boucles) boucles(notes) else echeances(notes)).take(MAX)
        }

        private fun boucles(notes: List<Note>) =
            Boucles.recentes(notes).sortedWith(compareByDescending<ca.calepin.ui.ElementBoucle> { it.note.modified }.thenBy { it.boucle.ligne }).map { e ->
                val genre = when (e.boucle.genre) {
                    Analyse.Genre.PROMESSE -> t("Promis")
                    Analyse.Genre.ATTENTE -> t("En attente")
                    Analyse.Genre.QUESTION -> t("Question")
                }
                val meta = listOfNotNull(genre, e.boucle.personne, e.note.titreAffiche.ifEmpty { t("Nouvelle note") }).joinToString(" · ")
                Rangee.Ligne(e.note.id, e.boucle.ligne, e.boucle.texte, meta)
            }

        private fun echeances(notes: List<Note>): List<Rangee> {
            val maintenant = LocalDateTime.now()
            val auj = maintenant.toLocalDate()
            val titres = listOf(
                t("En retard") to P.danger, t("Aujourd'hui") to P.averti, t("Demain") to P.accent,
                t("Cette semaine") to P.accent, t("Plus tard") to P.textePale, t("Sans date") to P.textePale,
            )
            return elementsEcheances(notes, auj).filter { !it.faite }.groupBy { groupeEcheance(it, maintenant) }.toSortedMap().flatMap { (g, liste) ->
                val (titre, couleur) = titres[g]
                listOf(Rangee.Groupe("${titre.uppercase()}  ${liste.size}", couleur)) + liste.map { e ->
                    Rangee.Ligne(e.noteId, e.ligne, e.texte, e.titreNote, e.due?.let { Echeances.libelle(it, auj, Langue.anglais) }, g == 0)
                }
            }
        }

        override fun getCount() = rangees.size

        override fun getViewAt(position: Int): RemoteViews? = when (val r = rangees.getOrNull(position)) {
            null -> null
            is Rangee.Groupe -> RemoteViews(ctx.packageName, R.layout.widget_groupe).apply { ecrire(R.id.groupe, r.titre, r.couleur) }
            is Rangee.Ligne -> ligne(r)
        }

        private fun ligne(r: Rangee.Ligne) = RemoteViews(ctx.packageName, R.layout.widget_item).apply {
            setImageViewResource(R.id.carte, if (P.carre) R.drawable.widget_carre else R.drawable.widget_carte)
            teinter(R.id.carte, P.surface)
            setImageViewResource(R.id.coche, if (boucles) R.drawable.widget_coche else R.drawable.widget_case)
            teinter(R.id.coche, if (boucles) P.succes else P.icone)
            setContentDescription(R.id.coche, t(if (boucles) "Réglé" else "Marquer fait"))
            ecrire(R.id.texte, r.texte, P.texteFort)
            ecrire(R.id.meta, r.meta, P.textePale)
            setViewVisibility(R.id.date, if (r.due == null) View.GONE else View.VISIBLE)
            if (r.due != null) {
                ecrire(R.id.date, r.due, if (r.retard) Color(0xFFF87171) else P.accent)
                val fond = if (P.carre) 0 else if (r.retard) R.drawable.widget_puce_rouge else R.drawable.widget_puce_bleue
                setInt(R.id.date, "setBackgroundResource", fond)
            }
            fun geste(regler: Boolean) = Intent().putExtra(WidgetActivity.NOTE, r.note).putExtra(WidgetActivity.LIGNE, r.ligne)
                .putExtra(WidgetActivity.TEXTE, r.texte).putExtra(WidgetActivity.BOUCLE, boucles).putExtra(WidgetActivity.REGLER, regler)
            setOnClickFillInIntent(R.id.item, geste(false))
            setOnClickFillInIntent(R.id.coche, geste(true))
        }

        override fun getLoadingView(): RemoteViews? = null
        override fun getViewTypeCount() = 2
        override fun getItemId(position: Int) = position.toLong()
        override fun hasStableIds() = false
    }
}

private const val MAX = 100

/** A tap on a row of a list widget: checks the task, closes the loop, or opens the note. */
class WidgetActivity : Activity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        val note = intent.getStringExtra(NOTE)
        if (note != null) {
            Depot.demarrer(this)
            if (intent.getBooleanExtra(REGLER, false)) regler(note) else {
                startActivity(Intent(this, MainActivity::class.java).putExtra(MainActivity.NOTE, note).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
            }
        }
        finish()
    }

    /** The note may have changed since the widget was drawn: the line must still say the same thing. */
    private fun regler(id: String) {
        val ligne = intent.getIntExtra(LIGNE, -1)
        val texte = intent.getStringExtra(TEXTE)
        val corps = Widgets.notes(this).firstOrNull { it.id == id }?.body ?: return Widgets.rafraichir()
        val boucle = intent.getBooleanExtra(BOUCLE, false)
        val lignes = if (boucle) Analyse.boucles(corps).filter { it.texte == texte }.map { it.ligne }
        else Analyse.taches(corps).filter { !it.faite && it.texte == texte }.map { it.ligne }
        val la = lignes.minByOrNull { kotlin.math.abs(it - ligne) } ?: return Widgets.rafraichir()
        if (boucle) Depot.fermerBoucle(id, la) else Depot.basculerTache(id, la)
    }

    companion object {
        const val NOTE = "note"
        const val LIGNE = "ligne"
        const val TEXTE = "texte"
        const val BOUCLE = "boucle"
        const val REGLER = "regler"
    }
}
