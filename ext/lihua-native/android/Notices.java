package io.github.songkeys.lihua;

import android.app.Notification;
import android.app.NotificationChannel;
import android.app.NotificationManager;
import android.app.PendingIntent;
import android.content.Context;
import android.content.Intent;
import android.graphics.Typeface;
import android.icu.text.DateIntervalFormat;
import android.icu.util.DateInterval;
import android.icu.util.TimeZone;
import android.icu.util.ULocale;
import android.net.Uri;
import android.service.notification.StatusBarNotification;
import android.text.SpannableStringBuilder;
import android.text.style.StyleSpan;

import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;

import java.util.ArrayList;
import java.util.List;

/** What Android shows for Lihua: a notification for each conversation, and one sound for all that came at once. */
final class Notices {
    /** The channel, the group, and the tag of what holds that together. The others go by their conversation. */
    private static final String MAIL = "mail";
    private static final int ID = 1;

    static void show(Context app, String channel, String notices) throws JSONException {
        NotificationManager manager = manager(app);
        manager.createNotificationChannel(new NotificationChannel(MAIL, channel, NotificationManager.IMPORTANCE_DEFAULT));
        JSONArray all = new JSONArray(notices);
        for (int i = 0; i < all.length(); i++) {
            JSONObject it = all.getJSONObject(i);
            String id = it.getString("id"), subject = it.getString("subject"), text = it.getString("text");
            boolean back = it.getBoolean("back");
            // The app follows it as it does one from elsewhere.
            Intent open = new Intent(Intent.ACTION_VIEW, Uri.parse("lihua://" + id));
            // Folded, it shows what the letter is called, but not how it begins.
            manager.notify(id, ID, notice(app, open.setPackage(app.getPackageName()))
                    .setContentTitle(it.getString("title"))
                    .setSubText(back ? text : null)
                    .setContentText(subject)
                    .setStyle(new Notification.BigTextStyle().bigText(words(subject, back ? "" : text)))
                    .setWhen(it.getLong("at"))
                    .build());
        }
        Intent open = app.getPackageManager().getLaunchIntentForPackage(app.getPackageName());
        manager.notify(MAIL, ID, notice(app, open).setGroupSummary(true).build());
    }

    private static Notification.Builder notice(Context app, Intent open) {
        // NSH draws it from the outline that is the app's icon in one color.
        int icon = app.getResources().getIdentifier("nsh_notification_icon", "drawable", app.getPackageName());
        return new Notification.Builder(app, MAIL)
                .setSmallIcon(icon)
                .setCategory(Notification.CATEGORY_EMAIL)
                .setShowWhen(true)
                .setAutoCancel(true)
                .setGroup(MAIL)
                .setGroupAlertBehavior(Notification.GROUP_ALERT_SUMMARY)
                .setContentIntent(PendingIntent.getActivity(app, 0, open, PendingIntent.FLAG_IMMUTABLE));
    }

    /** What a letter is called has a line of its own. It stands out up to Android 15: later ones show all words alike. */
    private static CharSequence words(String subject, String text) {
        SpannableStringBuilder words = new SpannableStringBuilder(subject);
        words.setSpan(new StyleSpan(Typeface.BOLD), 0, words.length(), 0);
        return text.isEmpty() ? words : words.append("\n").append(text);
    }

    /** What still lies there, by its ids with spaces between them. */
    static String lying(Context app) {
        return String.join(" ", ids(app));
    }

    /** Takes some of these away. */
    static void take(Context app, String over) {
        // Android is not done with it at once, so it would still name them after that.
        List<String> left = ids(app);
        for (String id : over.split(" ")) {
            manager(app).cancel(id, ID);
            left.remove(id);
        }
        // It holds nothing together any more.
        if (left.isEmpty()) manager(app).cancel(MAIL, ID);
    }

    private static List<String> ids(Context app) {
        List<String> ids = new ArrayList<>();
        for (StatusBarNotification it : manager(app).getActiveNotifications()) {
            if (MAIL.equals(it.getNotification().getChannelId()) && !MAIL.equals(it.getTag())) ids.add(it.getTag());
        }
        return ids;
    }

    private static NotificationManager manager(Context app) {
        return app.getSystemService(NotificationManager.class);
    }

    /** From when to when something takes place, or on which days in UTC. */
    static String time(String locale, long from, long to, boolean days) {
        DateIntervalFormat format =
                DateIntervalFormat.getInstance(days ? "EEEMMMd" : "EEEMMMdjmm", ULocale.forLanguageTag(locale));
        format.setTimeZone(days ? TimeZone.getTimeZone("UTC") : TimeZone.getDefault());
        return format.format(new DateInterval(from, to));
    }
}
