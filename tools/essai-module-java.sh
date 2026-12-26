#!/bin/bash
# Journaux.java sans téléphone : de fausses classes Android dont l'appli « gèle » (plus rien ne tourne sur ses fils).
#   essai-module-java.sh [Journaux.java]     par défaut le module d'ici ; vérifie aussi qu'il compile avec le vrai android.jar
set -euo pipefail
module=$(readlink -f "${1:-$(dirname "$0")/../modules/Journaux.java}")
java=${JAVA_HOME:-/usr/lib/jvm/java-21-openjdk}/bin
sdk=${ANDROID_HOME:-$HOME/Android/Sdk}/platforms/android-36/android.jar
t=$(mktemp -d)
trap 'rm -r "$t"' EXIT
mkdir -p "$t/vrai/essai" "$t/faux/essai" "$t/c1" "$t/c2"
sed 's/^package .*/package essai;/' "$module" | tee "$t/vrai/essai/Journaux.java" > "$t/faux/essai/Journaux.java"
"$java/javac" --release 17 -nowarn -Xlint:-options -encoding UTF-8 -cp "$sdk" -d "$t/c1" "$t/vrai/essai/Journaux.java"
echo "ok   compile avec le vrai android.jar"

classe() { mkdir -p "$t/faux/${1%/*}"; { echo "package $(echo "${1%/*}" | tr / .);"; cat; } > "$t/faux/$1.java"; }
classe android/os/Bundle <<< 'public class Bundle {}'
classe android/os/Looper <<< 'public class Looper {}'
classe android/os/Process <<< 'public class Process { public static final int THREAD_PRIORITY_BACKGROUND = 10; }'
classe android/os/Build <<< 'public class Build { public static class VERSION { public static int SDK_INT = 36; } }'
classe android/util/Log <<< 'public class Log { public static int w(String a, String b) { System.out.println(b); return 0; } public static int w(String a, String b, Throwable e) { return w(a, b + e); } }'
classe android/content/res/Configuration <<< 'public class Configuration {}'
classe android/content/ComponentCallbacks2 <<< 'public interface ComponentCallbacks2 { void onTrimMemory(int n); void onLowMemory(); void onConfigurationChanged(android.content.res.Configuration c); }'
classe android/content/pm/PackageInfo <<< 'public class PackageInfo { public String versionName = "1.0"; }'
classe android/content/pm/PackageManager <<< 'public class PackageManager { public PackageInfo getPackageInfo(String p, int f) { return new PackageInfo(); } }'
classe android/content/Context <<'F'
import java.io.File;
public class Context {
    public static File dossier;
    public ComponentCallbacks2 memoire;
    public Context getApplicationContext() { return this; }
    public String getPackageName() { return "essai"; }
    public android.content.pm.PackageManager getPackageManager() { return new android.content.pm.PackageManager(); }
    public File[] getExternalFilesDirs(String t) { return new File[]{new File(dossier, "interne"), new File(dossier, "sd")}; }
    public void registerComponentCallbacks(ComponentCallbacks2 c) { memoire = c; }
}
F
classe android/app/Activity <<< 'public class Activity {}'
classe android/app/Application <<'F'
import android.os.Bundle;
public class Application extends android.content.Context {
    public ActivityLifecycleCallbacks ecrans;
    public void registerActivityLifecycleCallbacks(ActivityLifecycleCallbacks c) { ecrans = c; }
    public interface ActivityLifecycleCallbacks {
        void onActivityCreated(Activity a, Bundle b); void onActivityStarted(Activity a); void onActivityResumed(Activity a);
        void onActivityPaused(Activity a); void onActivityStopped(Activity a); void onActivitySaveInstanceState(Activity a, Bundle b);
        void onActivityDestroyed(Activity a);
    }
}
F
classe android/os/HandlerThread <<< 'public class HandlerThread { public HandlerThread(String n, int p) {} public void start() {} public Looper getLooper() { return new Looper(); } }'
classe android/os/Handler <<'F'
import java.util.concurrent.*;
public class Handler {
    public static volatile boolean gele;
    private final ScheduledThreadPoolExecutor fil = new ScheduledThreadPoolExecutor(1, r -> { Thread t = new Thread(r); t.setDaemon(true); return t; });
    private final ConcurrentLinkedQueue<Object[]> file = new ConcurrentLinkedQueue<>();
    public Handler(Looper l) {}
    public boolean post(Runnable r) { return postDelayed(r, 0); }
    public boolean postDelayed(Runnable r, long ms) {
        file.add(new Object[]{r, fil.schedule(() -> { if (!gele) r.run(); }, ms, TimeUnit.MILLISECONDS)});
        return true;
    }
    public void removeCallbacks(Runnable r) { file.removeIf(o -> o[0] == r && (((Future<?>) o[1]).cancel(false) || true)); }
}
F
classe org/json/JSONException <<< 'public class JSONException extends Exception {}'
classe org/json/JSONObject <<'F'
import java.util.*;
public class JSONObject {
    public static final Object NULL = null;
    private final Map<String, Object> m = new LinkedHashMap<>();
    public JSONObject put(String k, Object v) throws JSONException { m.put(k, v); return this; }
    public static String quote(String s) { return "\"" + s.replace("\"", "\\\"") + "\""; }
    public String toString() {
        StringJoiner j = new StringJoiner(",", "{", "}");
        m.forEach((k, v) -> j.add(quote(k) + ":" + (v instanceof String ? quote((String) v) : v)));
        return j.toString();
    }
}
F
classe essai/Essai <<'F'
import android.app.*;
import android.os.Handler;
import java.io.File;
import java.nio.file.*;
public class Essai {
    static int rates;
    static String lu() throws Exception {
        StringBuilder b = new StringBuilder();
        for (String s : new String[]{"sd", "interne"}) {
            File[] l = new File(android.content.Context.dossier, s + "/journaux/essai").listFiles();
            if (l != null) for (File f : l) b.append(Files.readString(f.toPath()));
        }
        return b.toString();
    }
    static void ok(boolean c, String t) { System.out.println((c ? "ok   " : "RATÉ ") + t); if (!c) rates++; }
    static void dort(int ms) throws Exception { Thread.sleep(ms); }
    public static void main(String[] a) throws Exception {
        android.content.Context.dossier = new File(a[0]);
        Application app = new Application();
        Activity ecran = new Activity();
        Journaux.ouvrir(app, "essai");
        Journaux.noter("recu", "ms", 3);
        dort(2600);
        ok(lu().contains("\"recu\"") && lu().contains("\"demarrage\""), "en arrière-plan : écrit avant le gel (2 s)");
        if (app.ecrans == null) { System.out.println("RATÉ ne suit pas les écrans"); System.exit(1); }
        app.ecrans.onActivityStarted(ecran);
        Journaux.noter("touche");
        dort(2600);
        ok(!lu().contains("\"touche\""), "écran visible : attend, par paquets");
        app.ecrans.onActivityStopped(ecran);
        dort(200);
        Handler.gele = true;
        ok(lu().contains("\"touche\""), "écran quitté : écrit tout de suite");
        Handler.gele = false;
        app.ecrans.onActivityStarted(ecran);
        Journaux.erreur("adb", new java.io.IOException("non"));
        dort(200);
        ok(lu().contains("\"adb\""), "erreur : écrite tout de suite, même écran visible");
        Journaux.noter("ligne");
        app.memoire.onTrimMemory(20);
        dort(200);
        ok(lu().contains("\"ligne\""), "mémoire réclamée : écrit tout de suite");
        Handler.gele = true;
        Journaux.noter("arret", "cause", "fin");
        ok(lu().contains("\"arret\""), "arret : écrit avant de rendre la main, même gelée");
        Handler.gele = false;
        for (int i = 0; i < 5000; i++) Journaux.noter("rafale", "i", i);
        app.ecrans.onActivityStopped(ecran);
        dort(400);
        ok(lu().split("\"rafale\"").length == 5001, "rafale de 5000 lignes : aucune perdue, aucune en double");
        System.exit(rates > 0 ? 1 : 0);
    }
}
F
"$java/javac" --release 17 -nowarn -Xlint:-options -encoding UTF-8 -d "$t/c2" $(find "$t/faux" -name '*.java')
"$java/java" -cp "$t/c2" essai.Essai "$t/donnees"
