# The scene recorder (bots/tools/record.py watch) as a pod (infra/k8s/ops/recorder.yaml): the ops image plus Playwright
# (pinned to the host venv's 1.65.2) with chromium-headless-shell and its system deps, and Debian's ffmpeg (libx264).
# libatomic1: Playwright's bundled node driver needs it (debian slim lacks it).
# tini is PID 1: python as PID 1 ignores SIGTERM (every restart waited out the grace period) and reaps no zombies.
# Built by scripts/ops.sh image on top of rsarmy/ops:<sha>.
ARG OPS=rsarmy/ops:dev
FROM ${OPS}
USER root
ENV PLAYWRIGHT_BROWSERS_PATH=/ms-playwright
RUN apt-get update && apt-get install -y --no-install-recommends python3-venv ffmpeg libatomic1 tini \
    && python3 -m venv /opt/pw && /opt/pw/bin/python -m pip install --no-cache-dir playwright==1.65.2 \
    && /opt/pw/bin/python -m playwright install --with-deps chromium-headless-shell \
    && chmod -R a+rX /ms-playwright && rm -rf /var/lib/apt/lists/*
USER 1000
ENTRYPOINT ["/usr/bin/tini", "--", "/opt/pw/bin/python", "/app/bots/tools/record.py"]
