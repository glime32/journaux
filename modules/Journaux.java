package PAQUET;

import android.app.Activity;
import android.app.Application;
import android.content.ComponentCallbacks2;
import android.content.Context;
import android.content.res.Configuration;
import android.os.Bundle;
import android.os.Handler;
import android.os.HandlerThread;
import android.util.Log;

import org.json.JSONException;
import org.json.JSONObject;

import java.io.File;
import java.io.FileOutputStream;
import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.text.SimpleDateFormat;
import java.util.ArrayList;
import java.util.Date;
import java.util.List;
import java.util.Locale;
import java.util.regex.Pattern;

/**
 * À copier dans une appli Android, en changeant le paquet.
 *
 * Journaux.ouvrir(this, "musique") dans Application.onCreate, puis
 * Journaux.noter("reglage", "nom", "ecran", "avant", 30, "apres", 60) ; Journaux.erreur("adb", e).
 *
 * Fichiers : carte SD si elle est là, sinon mémoire : Android/data/PAQUET/files/journaux/APPLI/AAAA-MM-JJ.jsonl,
 * 14 jours, 5 Mo par jour. Les lignes attendent en mémoire, 30 s au plus quand un écran de l'appli est visible, 2 s sinon :
 * Android gèle une appli quelques secondes après son passage en arrière-plan, et une ligne en attente s'y perd.
 * Une erreur part tout de suite, « arret » avant même de rendre la main. Aucune alarme, aucun réveil.
 */
final class Journaux {
    private static final long MAX_JOUR = 5_000_000;
    private static final int GARDE_JOURS = 14;
    private static final int ATTENTE_DEVANT_MS = 30_000;
    private static final int ATTENTE_DERRIERE_MS = 2_000;
    private static final int PAQUET_MAX = 16_000;
    private static final Pattern INTERDIT = Pattern.compile(
            "(.*_)?(passe|password|token|jeton|secret|cookie|message|contact|url|adresse|ssid|titre|title|caption|historique|recherche|presse_papiers)(_.*)?",
            Pattern.CASE_INSENSITIVE);
    private static final Pattern LIEN = Pattern.compile("(\\w+://)(?:[^\\s/@]*@)?([^\\s/?#\"')>]*)[/?#][^\\s\"')>]+");
    private static final Pattern MAIL = Pattern.compile("[^\\s@]+@[^\\s@]+\\.[^\\s@]+");

    private static final StringBuilder attente = new StringBuilder();
    private static final SimpleDateFormat HEURE = new SimpleDateFormat("yyyy-MM-dd'T'HH:mm:ss.SSSXXX", Locale.ROOT);
    private static Context ctx;
    private static String appli, version, session;
    private static Handler fil;
    private static boolean prevu;
    private static volatile int ecrans;
    private static final Runnable VIDER = Journaux::vider;

    private Journaux() {}

    static synchronized void ouvrir(Context c, String nom) {
        if (ctx != null) return;
        ctx = c.getApplicationContext();
        appli = nom;
        session = Long.toString(System.currentTimeMillis(), 36);
        session = session.substring(session.length() - 6);
        try {
            version = ctx.getPackageManager().getPackageInfo(ctx.getPackageName(), 0).versionName;
        } catch (Exception e) {
            version = "?";
        }
        HandlerThread t = new HandlerThread("journaux", android.os.Process.THREAD_PRIORITY_BACKGROUND);
        t.start();
        fil = new Handler(t.getLooper());
        fil.post(Journaux::menage);
        guetter();
        Thread.UncaughtExceptionHandler avant = Thread.getDefaultUncaughtExceptionHandler();
        Thread.setDefaultUncaughtExceptionHandler((th, e) -> {
            StackTraceElement[] pile = e.getStackTrace();
            ecrire("erreur", "plantage", "fil", th.getName(), "erreur", e.toString(),
                    "ou", pile.length > 0 ? pile[0].toString() : "?");
            vider();
            if (avant != null) avant.uncaughtException(th, e);
        });
        noter("demarrage", "android", android.os.Build.VERSION.SDK_INT);
    }

    /** Vide dès que l'appli passe derrière, sans attendre qu'on y pense dans chaque écran. */
    private static void guetter() {
        if (ctx instanceof Application) ((Application) ctx).registerActivityLifecycleCallbacks(new Application.ActivityLifecycleCallbacks() {
            @Override public void onActivityStarted(Activity a) { ecrans++; }
            @Override public void onActivityStopped(Activity a) {
                ecrans = Math.max(0, ecrans - 1);
                viderVite();
            }
            @Override public void onActivityCreated(Activity a, Bundle b) {}
            @Override public void onActivityResumed(Activity a) {}
            @Override public void onActivityPaused(Activity a) {}
            @Override public void onActivitySaveInstanceState(Activity a, Bundle b) {}
            @Override public void onActivityDestroyed(Activity a) {}
        });
        ctx.registerComponentCallbacks(new ComponentCallbacks2() {
            @Override public void onTrimMemory(int niveau) { viderVite(); }
            @Override public void onLowMemory() { viderVite(); }
            @Override public void onConfigurationChanged(Configuration c) {}
        });
    }

    /** Sur le fil du journal, une seule écriture même pour dix erreurs de suite. */
    private static void viderVite() {
        fil.removeCallbacks(VIDER);
        fil.post(VIDER);
    }

    /** Détails : une clé, une valeur, une clé, une valeur… */
    static void noter(String evenement, Object... details) {
        ecrire("", evenement, details);
    }

    static void alerte(String evenement, Object... details) {
        ecrire("alerte", evenement, details);
    }

    static void erreur(String evenement, Throwable e, Object... details) {
        Object[] tout = java.util.Arrays.copyOf(details, details.length + 2);
        tout[details.length] = "erreur";
        tout[details.length + 1] = e.toString();
        ecrire("erreur", evenement, tout);
    }

    private static void ecrire(String niveau, String evenement, Object... d) {
        if (ctx == null) return;
        long now = System.currentTimeMillis();
        try {
            JSONObject o = new JSONObject();
            for (int i = 0; i + 1 < d.length; i += 2) {
                String cle = String.valueOf(d[i]);
                Object v = d[i + 1];
                if (INTERDIT.matcher(cle).matches()) v = "(caché)";
                else if (v == null) v = JSONObject.NULL;
                else if (!(v instanceof Number || v instanceof Boolean)) v = nettoyer(v.toString());
                o.put(cle, v);
            }
            synchronized (attente) {
                attente.append("{\"t\":\"").append(HEURE.format(new Date(now)))
                        .append("\",\"a\":\"").append(appli)
                        .append("\",\"v\":").append(JSONObject.quote(version))
                        .append(",\"s\":\"").append(session).append('"');
                if (!niveau.isEmpty()) attente.append(",\"n\":\"").append(niveau).append('"');
                attente.append(",\"e\":").append(JSONObject.quote(evenement))
                        .append(",\"d\":").append(o).append("}\n");
                if (niveau.equals("erreur") || attente.length() > PAQUET_MAX) viderVite();
                else if (!prevu) {
                    prevu = true;
                    fil.postDelayed(VIDER, ecrans > 0 ? ATTENTE_DEVANT_MS : ATTENTE_DERRIERE_MS);
                }
            }
            if (evenement.startsWith("arret")) vider();
        } catch (JSONException e) {
            Log.w("Journaux", evenement, e);
        }
    }

    /** À appeler à la fin d'un service ou d'un récepteur ; les écrans qui passent derrière sont vus par guetter(). */
    static void vider() {
        byte[] b;
        synchronized (attente) {
            prevu = false;
            if (fil != null) fil.removeCallbacks(VIDER);
            if (attente.length() == 0) return;
            b = attente.toString().getBytes(StandardCharsets.UTF_8);
            attente.setLength(0);
        }
        String nom = new SimpleDateFormat("yyyy-MM-dd", Locale.ROOT).format(new Date()) + ".jsonl";
        for (File d : dossiers()) {
            File f = new File(d, nom);
            if (f.length() > MAX_JOUR) return;
            try (FileOutputStream w = new FileOutputStream(f, true)) {
                w.write(b);
                return;
            } catch (IOException e) {
                Log.w("Journaux", "pas écrit : " + e.getMessage());
            }
        }
    }

    /** La carte SD d'abord. Pas de canWrite() : juste après la création du dossier, il y répond faux. */
    private static List<File> dossiers() {
        List<File> bons = new ArrayList<>();
        File[] l = ctx.getExternalFilesDirs(null);
        for (int i = l.length - 1; i >= 0; i--) {
            if (l[i] == null) continue;
            File d = new File(l[i], "journaux/" + appli);
            if (d.isDirectory() || d.mkdirs()) bons.add(d);
        }
        return bons;
    }

    private static void menage() {
        String limite = new SimpleDateFormat("yyyy-MM-dd", Locale.ROOT)
                .format(new Date(System.currentTimeMillis() - GARDE_JOURS * 86_400_000L));
        for (File d : dossiers()) {
            String[] noms = d.list();
            if (noms == null) continue;
            for (String n : noms) if (n.endsWith(".jsonl") && n.compareTo(limite) < 0) new File(d, n).delete();
        }
    }

    private static String nettoyer(String t) {
        t = MAIL.matcher(LIEN.matcher(t).replaceAll("$1$2/…")).replaceAll("(e-mail)");
        return t.length() > 500 ? t.substring(0, 500) + "…" : t;
    }
}
