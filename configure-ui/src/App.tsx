import { Suspense } from "react";
import Box from "@mui/material/Box";
import CircularProgress from "@mui/material/CircularProgress";
import { Navigate, Route, Routes } from "react-router-dom";
import { ErrorBoundary } from "./components/ErrorBoundary";
import { Layout } from "./components/Layout";
import { ConfigProvider } from "./contexts/ConfigProvider";
import { DeviceProvider } from "./contexts/DeviceProvider";
import { ToastProvider } from "./contexts/ToastProvider";
import { UnsavedProvider } from "./contexts/UnsavedProvider";
import { useBlockNumberInputWheel } from "./hooks/useBlockNumberInputWheel";
import { useScrollToTop } from "./hooks/useScrollToTop";

function BootFallback() {
  return (
    <Box
      sx={{
        minHeight: "100vh",
        width: "100%",
        display: "grid",
        placeItems: "center",
        backgroundColor: "var(--background)",
      }}
    >
      <CircularProgress size={28} />
    </Box>
  );
}

function App() {
  useScrollToTop();
  useBlockNumberInputWheel();

  return (
    <DeviceProvider>
      <ToastProvider>
        <UnsavedProvider>
          <ConfigProvider>
            <ErrorBoundary>
              <Suspense fallback={<BootFallback />}>
                <Routes>
                  <Route path="/" element={<Navigate to="/device" replace />} />
                  <Route path="/config" element={<Navigate to="/ai-config" replace />} />
                  <Route path="/display-config" element={<Navigate to="/device-config/display" replace />} />
                  <Route path="*" element={<Layout />} />
                </Routes>
              </Suspense>
            </ErrorBoundary>
          </ConfigProvider>
        </UnsavedProvider>
      </ToastProvider>
    </DeviceProvider>
  );
}

export default App;
