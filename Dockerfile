FROM rust:1-slim AS engine
WORKDIR /build
COPY engine/ .
RUN cargo build --release

FROM python:3.12-slim
WORKDIR /app
ENV PYTHONUNBUFFERED=1
COPY requirements.txt .
RUN pip install --no-cache-dir -r requirements.txt
COPY bot/ bot/
COPY main.py .
COPY --from=engine /build/target/release/noti-engine /usr/local/bin/noti-engine
CMD ["python", "main.py"]
