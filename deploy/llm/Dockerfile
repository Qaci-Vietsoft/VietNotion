# Mô hình ngôn ngữ nhỏ cho Copilot của VietNotion: llama.cpp server (chỉ CPU) + Gemma 3 4B bản nén
# Q4_K_M (~2,5 GB) dựng sẵn trong ảnh, để container bật lại là phục vụ được, không phải tải mô hình.
# Chỉ máy chủ VietNotion gọi tới (ingress nội bộ của Azure Container Apps), qua llm-gateway đã che PII.
# Mô hình theo Gemma Terms of Use: https://ai.google.dev/gemma/terms
FROM ghcr.io/ggml-org/llama.cpp:server

ADD https://huggingface.co/ggml-org/gemma-3-4b-it-GGUF/resolve/main/gemma-3-4b-it-Q4_K_M.gguf /models/gemma-3-4b-it-Q4_K_M.gguf

ENV LLAMA_ARG_MODEL=/models/gemma-3-4b-it-Q4_K_M.gguf \
    LLAMA_ARG_ALIAS=gemma3:4b \
    LLAMA_ARG_HOST=0.0.0.0 \
    LLAMA_ARG_PORT=8080 \
    LLAMA_ARG_CTX_SIZE=4096 \
    LLAMA_ARG_N_PARALLEL=1 \
    LLAMA_ARG_THREADS=4

EXPOSE 8080
