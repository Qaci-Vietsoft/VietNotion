/**
 * Trỏ thư viện vẽ về thư mục phông đi kèm ứng dụng (`public/excalidraw/`), để không có yêu cầu nào ra
 * CDN bên ngoài (dữ liệu và địa chỉ người dùng không rời tổ chức; chạy được cả khi mất mạng).
 *
 * **Phải là module riêng và được nạp trước thư viện.** Thư viện đọc `EXCALIDRAW_ASSET_PATH` ngay lúc nó
 * được nạp; mà các câu `import` luôn chạy trước mọi dòng lệnh của tệp, nên đặt biến này ngay trong
 * `CanvasStudio.tsx` là quá muộn — thư viện đã đọc mất giá trị mặc định (CDN) và treo ở "Loading scene…".
 */
(window as unknown as { EXCALIDRAW_ASSET_PATH: string }).EXCALIDRAW_ASSET_PATH = "/excalidraw/";

export {};
