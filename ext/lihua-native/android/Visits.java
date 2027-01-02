package io.github.songkeys.lihua;

import android.app.job.JobInfo;
import android.app.job.JobParameters;
import android.app.job.JobScheduler;
import android.app.job.JobService;
import android.content.ComponentName;
import android.content.Context;
import android.os.Build;

/**
 * Has Android look for new mail while Lihua is not open. That goes on in a process of its own (the manifest says so),
 * since NSH sets up what the engine asks of Android only where it shows an app, and takes it ill if somebody else has.
 */
public final class Visits extends JobService {
    private static final int JOB = 1, NOW = 2;

    /** Plans them as often as Android allows, which is every quarter of an hour, or no more. */
    static void plan(Context app, boolean wanted) {
        JobScheduler jobs = app.getSystemService(JobScheduler.class);
        if (!wanted) {
            jobs.cancel(JOB);
            return;
        }
        JobInfo job = new JobInfo.Builder(JOB, new ComponentName(app, Visits.class))
                .setPeriodic(JobInfo.getMinPeriodMillis())
                .setRequiredNetworkType(JobInfo.NETWORK_TYPE_ANY)
                .setPersisted(true)
                .build();
        // The same again would begin to wait anew, and never have waited long enough for whoever looks in often.
        if (!job.equals(jobs.getPendingJob(JOB))) jobs.schedule(job);
    }

    /** Has Android look for it right away, or else as soon as there is a network. What waits to be sent leaves with that. */
    static void now(Context app) {
        JobScheduler jobs = app.getSystemService(JobScheduler.class);
        JobInfo.Builder job = new JobInfo.Builder(NOW, new ComponentName(app, Visits.class))
                .setRequiredNetworkType(JobInfo.NETWORK_TYPE_ANY);
        if (Build.VERSION.SDK_INT >= 31) {
            if (jobs.schedule(job.setExpedited(true).build()) == JobScheduler.RESULT_SUCCESS) return;
            // Each app has only so much time a day for what cannot wait. Then it takes its turn.
            job.setExpedited(false);
        }
        jobs.schedule(job.build());
    }

    @Override
    public boolean onStartJob(JobParameters job) {
        new Thread(() -> {
            System.loadLibrary("nsh");
            visit(getApplicationContext());
            jobFinished(job, false);
        }).start();
        return true;
    }

    @Override
    public boolean onStopJob(JobParameters job) {
        return false;
    }

    private static native void visit(Context app);
}
