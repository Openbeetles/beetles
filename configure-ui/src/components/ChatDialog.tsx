import { useEffect, useMemo, useRef, useState } from "react";
import AddRoundedIcon from "@mui/icons-material/AddRounded";
import Box from "@mui/material/Box";
import Button from "@mui/material/Button";
import IconButton from "@mui/material/IconButton";
import InputAdornment from "@mui/material/InputAdornment";
import Stack from "@mui/material/Stack";
import TextField from "@mui/material/TextField";
import Typography from "@mui/material/Typography";
import SendRoundedIcon from "@mui/icons-material/SendRounded";
import { useTranslation } from "react-i18next";
import { translateChatApiError } from "./chatErrors";
import { shouldCloseChatDialog } from "./ChatDialogModel";
import { ChatMarkdownMessage } from "./ChatMarkdownMessage";
import { OsWindowDialog } from "./OsWindowDialog";
import { OsAppWindow } from "../desktop/OsAppWindow";
import {
  appendMarkdownStreamDelta,
  hasVisibleMarkdownText,
  normalizeMarkdownText,
} from "./ChatMarkdownMessageModel";
import "./ChatDialog.css";
import { useDeviceApi } from "../hooks/useDeviceApi";
import type {
  ChatSessionMessage,
  ChatSessionStreamEvent,
  ChatSessionSummary,
} from "../api/endpoints/sessions";
import { OS_ICON_DASHBOARD, OS_ICON_NAV } from "../config/osIcons";
import { Os3dIcon } from "./Os3dIcon";

interface ChatDialogProps {
  open: boolean;
  onClose: () => void;
  onMinimize: () => void;
  windowMode?: boolean;
  pendingPrompt?: string | null;
  onPendingPromptConsumed?: () => void;
}

interface ChatConversation {
  id: string;
  title: string;
  subtitle?: string;
  timeKey?: string;
  time?: string;
  unread?: number;
  online?: boolean;
  messageCount?: number;
}

interface ChatMessageView {
  id: string;
  author: "beetle" | "user";
  text: string;
  timeKey?: string;
  time?: string;
  pending?: boolean;
  streaming?: boolean;
  error?: boolean;
}

const CHAT_DIALOG_TITLE_ID = "chat-dialog-title";
const DEFAULT_CHAT_ID = "configure-ui:default";
const SESSION_LIST_LIMIT = 20;
const SESSION_MESSAGE_LIMIT = 50;

function stripMarkdownPreview(raw: string): string {
  return raw
    .replace(/```[\s\S]*?```/g, " ")
    .replace(/`([^`]+)`/g, "$1")
    .replace(/\*\*([^*]+)\*\*/g, "$1")
    .replace(/\*([^*]+)\*/g, "$1")
    .replace(/^#{1,6}\s+/gm, "")
    .replace(/\[([^\]]+)\]\([^)]+\)/g, "$1")
    .replace(/\s+/g, " ")
    .trim();
}

function conversationFromSession(
  session: ChatSessionSummary,
  fallbackTitle: string,
): ChatConversation {
  return {
    id: session.chat_id,
    title: session.title?.trim() || fallbackTitle,
    subtitle: stripMarkdownPreview(session.last_message?.preview ?? ""),
    timeKey: session.last_message ? "chat.recent" : undefined,
    online: true,
    messageCount: session.message_count,
  };
}

function messageFromSession(message: ChatSessionMessage): ChatMessageView {
  return {
    id: message.message_id,
    author: message.role === "user" ? "user" : "beetle",
    text: normalizeMarkdownText(message.content),
  };
}

function createEmptyConversation(title: string): ChatConversation {
  return {
    id: DEFAULT_CHAT_ID,
    title,
    subtitle: "",
    online: true,
    messageCount: 0,
  };
}

function ChatStreamActivity({ label }: { label: string }) {
  return (
    <span className="chat-stream-activity" role="status" aria-live="polite">
      <span>{label}</span>
      <span className="chat-stream-activity__dots" aria-hidden="true">
        <span />
        <span />
        <span />
      </span>
    </span>
  );
}

function ChatStreamCaret() {
  return <span className="chat-stream-caret" aria-hidden="true" />;
}

export function ChatDialog({
  open,
  onClose,
  onMinimize,
  windowMode = false,
  pendingPrompt = null,
  onPendingPromptConsumed,
}: ChatDialogProps) {
  const { t } = useTranslation();
  const { api, canAccessProtectedApis } = useDeviceApi();
  const [fullScreen, setFullScreen] = useState(false);
  const [activeId, setActiveId] = useState(DEFAULT_CHAT_ID);
  const [draft, setDraft] = useState("");
  const [conversations, setConversations] = useState<ChatConversation[]>(() => [
    createEmptyConversation(t("chat.defaultSessionTitle")),
  ]);
  const [messagesByChatId, setMessagesByChatId] = useState<Record<string, ChatMessageView[]>>({});
  const [sessionsLoaded, setSessionsLoaded] = useState(false);
  const [sessionNextCursor, setSessionNextCursor] = useState<string | null>(null);
  const [messageNextBeforeByChatId, setMessageNextBeforeByChatId] = useState<Record<string, string | null>>({});
  const [listLoading, setListLoading] = useState(false);
  const [listMoreLoading, setListMoreLoading] = useState(false);
  const [messagesLoading, setMessagesLoading] = useState(false);
  const [messagesMoreLoading, setMessagesMoreLoading] = useState(false);
  const [errorText, setErrorText] = useState<string | null>(null);
  const [isStreaming, setIsStreaming] = useState(false);
  const listRequestSeq = useRef(0);
  const detailRequestSeq = useRef(0);
  const streamAbortRef = useRef<AbortController | null>(null);
  const closeRequestedRef = useRef(false);
  const messagesScrollRef = useRef<HTMLDivElement | null>(null);
  const suppressNextAutoScrollRef = useRef(false);
  const activeConversation = useMemo(
    () =>
      conversations.find((conversation) => conversation.id === activeId) ??
      conversations[0],
    [activeId, conversations],
  );
  const activeChatId = activeConversation?.id;
  const activeMessages = activeConversation
    ? (messagesByChatId[activeConversation.id] ?? [])
    : [];
  const latestMessage = activeMessages[activeMessages.length - 1];
  const latestMessageScrollKey = latestMessage
    ? [
        activeChatId,
        activeMessages.length,
        latestMessage.id,
        latestMessage.text.length,
        latestMessage.pending ? "pending" : "settled",
        latestMessage.streaming ? "streaming" : "idle",
        latestMessage.error ? "error" : "ok",
      ].join(":")
    : `${activeChatId ?? ""}:empty`;

  const handleClose = () => {
    if (closeRequestedRef.current) return;
    closeRequestedRef.current = true;
    streamAbortRef.current?.abort();
    streamAbortRef.current = null;
    setIsStreaming(false);
    onClose();
  };

  const handleModalClose = (reason: "backdropClick" | "escapeKeyDown") => {
    if (!shouldCloseChatDialog(reason)) return;
    handleClose();
  };

  const handleNewSession = () => {
    if (isStreaming) return;
    const newId = `configure-ui:${Date.now()}`;
    const newConv: ChatConversation = {
      id: newId,
      title: `${t("chat.defaultSessionTitle")} #${conversations.length + 1}`,
      subtitle: "",
      online: true,
      messageCount: 0,
    };
    setConversations((prev) => [newConv, ...prev]);
    setMessagesByChatId((prev) => ({ ...prev, [newId]: [] }));
    setActiveId(newId);
    setErrorText(null);
  };

  useEffect(() => {
    if (open) {
      closeRequestedRef.current = false;
      return;
    }
    streamAbortRef.current?.abort();
    streamAbortRef.current = null;
    closeRequestedRef.current = false;
  }, [open]);

  useEffect(() => {
    if (!open || !canAccessProtectedApis) return;
    const requestSeq = listRequestSeq.current + 1;
    listRequestSeq.current = requestSeq;

    const loadSessions = async () => {
      setListLoading(true);
      setSessionsLoaded(false);
      setErrorText(null);
      const result = await api.sessions.list({ limit: SESSION_LIST_LIMIT });
      if (listRequestSeq.current !== requestSeq) return;
      setListLoading(false);
      const sessionItems = result.data?.items;
      if (!result.ok || !Array.isArray(sessionItems)) {
        setErrorText(translateChatApiError(t, result.error, "chat.loadFailed"));
        setConversations([createEmptyConversation(t("chat.defaultSessionTitle"))]);
        setSessionNextCursor(null);
        setActiveId(DEFAULT_CHAT_ID);
        setSessionsLoaded(true);
        return;
      }

      const nextConversations =
        sessionItems.length > 0
          ? sessionItems.map((session) =>
              conversationFromSession(session, t("chat.defaultSessionTitle")),
            )
          : [createEmptyConversation(t("chat.defaultSessionTitle"))];

      setConversations(nextConversations);
      setActiveId((currentId) =>
        nextConversations.some((conversation) => conversation.id === currentId)
          ? currentId
          : nextConversations[0]?.id ?? DEFAULT_CHAT_ID,
      );
      setSessionNextCursor(result.data?.next_cursor ?? null);
      setSessionsLoaded(true);
    };

    void loadSessions();
  }, [api, canAccessProtectedApis, open, t]);

  useEffect(() => {
    if (!open || !canAccessProtectedApis || !sessionsLoaded || !activeChatId) return;
    const chatId = activeChatId;
    const requestSeq = detailRequestSeq.current + 1;
    detailRequestSeq.current = requestSeq;

    const loadMessages = async () => {
      setMessagesLoading(true);
      setErrorText(null);
      const result = await api.sessions.getMessages({ chatId, limit: SESSION_MESSAGE_LIMIT });
      if (detailRequestSeq.current !== requestSeq) return;
      setMessagesLoading(false);
      const messageItems = result.data?.items;
      if (!result.ok || !Array.isArray(messageItems)) {
        setErrorText(translateChatApiError(t, result.error, "chat.loadFailed"));
        setMessagesByChatId((current) => ({ ...current, [chatId]: [] }));
        return;
      }
      setMessagesByChatId((current) => ({
        ...current,
        [chatId]: messageItems.map(messageFromSession),
      }));
      setMessageNextBeforeByChatId((current) => ({
        ...current,
        [chatId]: result.data?.next_before ?? null,
      }));
    };

    void loadMessages();
  }, [activeChatId, api, canAccessProtectedApis, open, sessionsLoaded, t]);

  useEffect(() => {
    if (!open || messagesLoading) return;
    if (suppressNextAutoScrollRef.current) {
      suppressNextAutoScrollRef.current = false;
      return;
    }
    const frame = window.requestAnimationFrame(() => {
      const scrollNode = messagesScrollRef.current;
      if (!scrollNode) return;
      scrollNode.scrollTo({
        top: scrollNode.scrollHeight,
        behavior: "auto",
      });
    });
    return () => window.cancelAnimationFrame(frame);
  }, [latestMessageScrollKey, messagesLoading, open]);

  const upsertConversation = (chatId: string, userText: string) => {
    setConversations((current) => {
      const exists = current.some((conversation) => conversation.id === chatId);
      const next = exists
        ? current.map((conversation) =>
            conversation.id === chatId
              ? {
                  ...conversation,
                  subtitle: userText,
                  timeKey: "chat.now",
                  time: undefined,
                  messageCount: (conversation.messageCount ?? 0) + 1,
                }
              : conversation,
          )
        : [
            createEmptyConversation(t("chat.defaultSessionTitle")),
            ...current.filter((conversation) => conversation.id !== DEFAULT_CHAT_ID),
          ];
      return next.map((conversation) =>
        conversation.id === chatId
          ? {
              ...conversation,
              id: chatId,
              title: conversation.title || t("chat.defaultSessionTitle"),
              subtitle: userText,
              timeKey: "chat.now",
              online: true,
            }
          : conversation,
      );
    });
  };

  const updateMessage = (
    chatId: string,
    messageId: string,
    update: (message: ChatMessageView) => ChatMessageView,
  ) => {
    setMessagesByChatId((current) => ({
      ...current,
      [chatId]: (current[chatId] ?? []).map((message) =>
        message.id === messageId ? update(message) : message,
      ),
    }));
  };

  const appendLocalExchange = (chatId: string, userText: string, assistantId: string) => {
    const userMessage: ChatMessageView = {
      id: `local-user-${Date.now()}`,
      author: "user",
      text: userText,
      timeKey: "chat.now",
    };
    const assistantMessage: ChatMessageView = {
      id: assistantId,
      author: "beetle",
      text: "",
      timeKey: "chat.now",
      pending: true,
      streaming: true,
    };
    setMessagesByChatId((current) => ({
      ...current,
      [chatId]: [...(current[chatId] ?? []), userMessage, assistantMessage],
    }));
  };

  const applyStreamEvent = (
    chatId: string,
    assistantId: string,
    event: ChatSessionStreamEvent,
    accumulatedRef: { current: string },
  ) => {
    if (event.type === "queued") {
      updateMessage(chatId, assistantId, (message) => ({
        ...message,
        pending: !hasVisibleMarkdownText(message.text),
        streaming: true,
      }));
      return;
    }
    if (event.type === "delta") {
      const accumulated = appendMarkdownStreamDelta(accumulatedRef.current, event.delta);
      const visible = hasVisibleMarkdownText(accumulated.rendered);
      accumulatedRef.current = accumulated.raw;
      updateMessage(chatId, assistantId, (message) => ({
        ...message,
        text: accumulated.rendered,
        pending: !visible,
        streaming: true,
      }));
      return;
    }
    if (event.type === "final") {
      updateMessage(chatId, assistantId, (message) => ({
        ...message,
        id: event.messageId ?? message.id,
        text: message.text || t("chat.noResponse"),
        pending: false,
        streaming: false,
      }));
      return;
    }
    if (event.type === "error") {
      updateMessage(chatId, assistantId, (message) => ({
        ...message,
        text: translateChatApiError(t, event.error, "chat.sendFailed"),
        pending: false,
        streaming: false,
        error: true,
      }));
    }
  };

  const loadMoreSessions = async () => {
    if (!sessionNextCursor || listMoreLoading || !canAccessProtectedApis) return;
    setListMoreLoading(true);
    const result = await api.sessions.list({
      cursor: sessionNextCursor,
      limit: SESSION_LIST_LIMIT,
    });
    setListMoreLoading(false);
    const sessionItems = result.data?.items;
    if (!result.ok || !Array.isArray(sessionItems)) {
      setErrorText(translateChatApiError(t, result.error, "chat.loadFailed"));
      return;
    }
    setConversations((current) => {
      const existingIds = new Set(current.map((conversation) => conversation.id));
      const appended = sessionItems
        .map((session) => conversationFromSession(session, t("chat.defaultSessionTitle")))
        .filter((conversation) => !existingIds.has(conversation.id));
      return [...current, ...appended];
    });
    setSessionNextCursor(result.data?.next_cursor ?? null);
  };

  const loadOlderMessages = async () => {
    if (!activeChatId || messagesMoreLoading || !canAccessProtectedApis) return;
    const before = messageNextBeforeByChatId[activeChatId];
    if (!before) return;
    setMessagesMoreLoading(true);
    const result = await api.sessions.getMessages({
      chatId: activeChatId,
      before,
      limit: SESSION_MESSAGE_LIMIT,
    });
    setMessagesMoreLoading(false);
    const messageItems = result.data?.items;
    if (!result.ok || !Array.isArray(messageItems)) {
      setErrorText(translateChatApiError(t, result.error, "chat.loadFailed"));
      return;
    }
    if (messageItems.length > 0) {
      suppressNextAutoScrollRef.current = true;
    }
    setMessagesByChatId((current) => ({
      ...current,
      [activeChatId]: [
        ...messageItems.map(messageFromSession),
        ...(current[activeChatId] ?? []),
      ],
    }));
    setMessageNextBeforeByChatId((current) => ({
      ...current,
      [activeChatId]: result.data?.next_before ?? null,
    }));
  };

  const sendText = async (rawText: string) => {
    const text = rawText.trim();
    if (!text || !activeConversation || isStreaming || !canAccessProtectedApis) return;
    const chatId = activeConversation.id;
    const assistantId = `local-assistant-${Date.now()}`;
    const accumulatedRef = { current: "" };
    const abortController = new AbortController();

    upsertConversation(chatId, text);
    appendLocalExchange(chatId, text, assistantId);
    setDraft("");
    setErrorText(null);
    setIsStreaming(true);
    streamAbortRef.current = abortController;

    const result = await api.sessions.streamMessage(
      { chat_id: chatId, content: text },
      (event) => applyStreamEvent(chatId, assistantId, event, accumulatedRef),
      { signal: abortController.signal },
    );

    if (streamAbortRef.current === abortController) {
      streamAbortRef.current = null;
    }
    setIsStreaming(false);
    if (abortController.signal.aborted) return;
    if (!result.ok) {
      const error = translateChatApiError(t, result.error, "chat.sendFailed");
      setErrorText(error);
      updateMessage(chatId, assistantId, (message) => ({
        ...message,
        text: error,
        pending: false,
        streaming: false,
        error: true,
      }));
      return;
    }
    updateMessage(chatId, assistantId, (message) => ({
      ...message,
      text: message.text || t("chat.noResponse"),
      pending: false,
      streaming: false,
    }));
  };

  const sendDraft = () => sendText(draft);

  useEffect(() => {
    const text = pendingPrompt?.trim();
    if (!open || !text || !sessionsLoaded || !activeConversation || isStreaming || !canAccessProtectedApis) {
      return;
    }
    onPendingPromptConsumed?.();
    const timer = window.setTimeout(() => {
      void sendText(text);
    }, 0);
    return () => window.clearTimeout(timer);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [open, pendingPrompt, sessionsLoaded, activeConversation, isStreaming, canAccessProtectedApis]);

  const newSessionBtn = (
    <Button
      size="small"
      variant="outlined"
      startIcon={<AddRoundedIcon fontSize="small" />}
      disabled={isStreaming || !canAccessProtectedApis}
      onClick={handleNewSession}
      sx={{ minHeight: 28, px: 1.25, fontSize: "0.78rem", fontWeight: 600 }}
    >
      {t("chat.newSession", { defaultValue: "新建会话" })}
    </Button>
  );

  const chatBody = (
      <Box
        sx={{
          flex: 1,
          minHeight: 0,
          display: "grid",
          gridTemplateColumns: { xs: "1fr", md: "264px minmax(0, 1fr)" },
          backgroundColor: "transparent",
        }}
      >
          <Box
            sx={{
              display: { xs: "none", md: "flex" },
              minHeight: 0,
              flexDirection: "column",
              borderRight: "1px solid var(--form-outline-rest)",
              backgroundColor: "var(--window-sidebar-glass)",
            }}
          >
            <Stack sx={{ px: 1.25, py: 1.25, overflow: "auto" }} spacing={0.75}>
              {listLoading ? (
                <Typography
                  sx={{
                    px: 1,
                    py: 1.4,
                    color: "var(--text-tertiary)",
                    fontSize: "var(--font-size-caption)",
                    fontWeight: 700,
                  }}
                >
                  {t("chat.loadingSessions")}
                </Typography>
              ) : null}
              {conversations.map((conversation) => {
                const selected = conversation.id === activeConversation.id;
                const title = conversation.title;
                const subtitle = conversation.subtitle ?? t("chat.emptySession");
                const time =
                  conversation.time ??
                  (conversation.timeKey ? t(conversation.timeKey) : "");
                return (
                  <Box
                    key={conversation.id}
                    component="button"
                    type="button"
                    onClick={() => setActiveId(conversation.id)}
                    sx={{
                      width: "100%",
                      minHeight: 70,
                      p: 1.15,
                      border: selected
                        ? "1px solid var(--card-glass-border)"
                        : "1px solid transparent",
                      borderRadius: "12px",
                      backgroundColor: selected
                        ? "var(--window-group-surface)"
                        : "transparent",
                      boxShadow: selected
                        ? "0 6px 16px -8px rgba(15, 23, 42, 0.08)"
                        : "none",
                      color: "inherit",
                      textAlign: "left",
                      cursor: "pointer",
                      display: "grid",
                      gridTemplateColumns: "40px minmax(0, 1fr) auto",
                      gap: 1,
                      alignItems: "center",
                      transition: "background-color 140ms ease",
                      "&:hover": {
                        backgroundColor: selected
                          ? "var(--window-group-surface)"
                          : "color-mix(in srgb, var(--foreground) 4.5%, transparent)",
                      },
                    }}
                  >
                    <Box
                      sx={{
                        width: 40,
                        height: 40,
                        borderRadius: "11px",
                        display: "grid",
                        placeItems: "center",
                        backgroundColor: "color-mix(in srgb, var(--primary) 10%, var(--window-group-surface))",
                        position: "relative",
                      }}
                    >
                      <Os3dIcon
                        src={OS_ICON_NAV["/channels-config"]}
                        variant="inline"
                      />
                      {conversation.online ? (
                        <Box
                          sx={{
                            position: "absolute",
                            right: 2,
                            bottom: 2,
                            width: 9,
                            height: 9,
                            borderRadius: "50%",
                            backgroundColor: "var(--semantic-success)",
                            border: "2px solid var(--card)",
                          }}
                        />
                      ) : null}
                    </Box>
                    <Box sx={{ minWidth: 0 }}>
                      <Stack direction="row" spacing={0.75} alignItems="center">
                        <Typography
                          noWrap
                          sx={{
                            color: "var(--text-primary)",
                            fontSize: "var(--font-size-body-sm)",
                            fontWeight: 700,
                          }}
                        >
                          {title}
                        </Typography>
                        {conversation.unread ? (
                          <Box
                            sx={{
                              minWidth: 18,
                              height: 18,
                              px: 0.55,
                              borderRadius: "var(--radius-full)",
                              display: "grid",
                              placeItems: "center",
                              color: "var(--primary-fg)",
                              backgroundColor: "var(--primary)",
                              fontSize: 11,
                              fontWeight: 800,
                            }}
                          >
                            {conversation.unread}
                          </Box>
                        ) : null}
                      </Stack>
                      <Typography
                        noWrap
                        sx={{
                          mt: 0.4,
                          color: "var(--text-tertiary)",
                          fontSize: "var(--font-size-caption)",
                        }}
                      >
                        {subtitle}
                      </Typography>
                    </Box>
                    <Typography
                      sx={{
                        alignSelf: "start",
                        color: "var(--text-tertiary)",
                        fontSize: 11,
                        fontWeight: 700,
                      }}
                    >
                      {time}
                    </Typography>
                  </Box>
                );
              })}
              {sessionNextCursor ? (
                <Button
                  variant="outlined"
                  size="small"
                  disabled={listMoreLoading}
                  onClick={() => void loadMoreSessions()}
                  sx={{
                    alignSelf: "stretch",
                    minHeight: 34,
                    borderRadius: "var(--radius-control)",
                    color: "var(--primary)",
                    borderColor: "var(--form-outline-focus)",
                    fontSize: "var(--font-size-caption)",
                    fontWeight: 700,
                    textTransform: "none",
                  }}
                >
                  {listMoreLoading ? t("chat.loadingSessions") : t("chat.loadMoreSessions")}
                </Button>
              ) : null}
            </Stack>
          </Box>

          <Box
            sx={{
              minWidth: 0,
              minHeight: 0,
              display: "flex",
              flexDirection: "column",
            }}
          >
            <Stack
              ref={messagesScrollRef}
              spacing={1.15}
              sx={{
                flex: 1,
                minHeight: 0,
                overflow: "auto",
                p: { xs: 1.5, sm: 2.25 },
              }}
            >
              {messagesLoading ? (
                <Typography
                  sx={{
                    color: "var(--text-tertiary)",
                    fontSize: "var(--font-size-body-sm)",
                    fontWeight: 700,
                  }}
                >
                  {t("chat.loadingMessages")}
                </Typography>
              ) : null}
              {!messagesLoading && messageNextBeforeByChatId[activeChatId ?? ""] ? (
                <Button
                  variant="outlined"
                  size="small"
                  disabled={messagesMoreLoading}
                  onClick={() => void loadOlderMessages()}
                  sx={{
                    alignSelf: "center",
                    minHeight: 34,
                    px: 1.5,
                    borderRadius: "var(--radius-control)",
                    color: "var(--primary)",
                    borderColor: "var(--form-outline-focus)",
                    fontSize: "var(--font-size-caption)",
                    fontWeight: 700,
                    textTransform: "none",
                  }}
                >
                  {messagesMoreLoading ? t("chat.loadingMessages") : t("chat.loadOlderMessages")}
                </Button>
              ) : null}
              {!messagesLoading && activeMessages.length === 0 ? (
                <Box
                  role={errorText ? "alert" : undefined}
                  aria-live={errorText ? "polite" : undefined}
                  sx={{
                    flex: 1,
                    minHeight: 0,
                    display: "flex",
                    alignItems: "center",
                    justifyContent: "center",
                    textAlign: "center",
                  }}
                >
                  <Stack
                    spacing={1.15}
                    alignItems="center"
                    sx={{
                      maxWidth: 560,
                      px: 2,
                      pb: { xs: 2, sm: 4 },
                    }}
                  >
                    {errorText ? (
                      <Box
                        sx={{
                          width: { xs: 68, sm: 82 },
                          height: { xs: 68, sm: 82 },
                        }}
                      >
                        <Os3dIcon
                          src={OS_ICON_DASHBOARD.faults}
                          alt=""
                          variant="tile"
                        />
                      </Box>
                    ) : null}
                    <Typography
                      sx={{
                        color: errorText
                          ? "color-mix(in srgb, var(--semantic-danger) 34%, var(--text-secondary))"
                          : "var(--text-tertiary)",
                        fontSize: "var(--font-size-body-sm)",
                        fontWeight: 700,
                        lineHeight: "var(--line-height-snug)",
                        overflowWrap: "anywhere",
                      }}
                    >
                      {errorText ?? t("chat.noMessages")}
                    </Typography>
                  </Stack>
                </Box>
              ) : null}
              {activeMessages.map((message) => {
                const isUser = message.author === "user";
                const showActivity =
                  !isUser &&
                  !message.error &&
                  message.pending &&
                  !hasVisibleMarkdownText(message.text);
                const showStreamingCaret =
                  !isUser &&
                  !message.error &&
                  Boolean(message.streaming) &&
                  hasVisibleMarkdownText(message.text);
                const text = message.text;
                const time =
                  message.time ?? (message.timeKey ? t(message.timeKey) : "");
                return (
                  <Box
                    key={message.id}
                    sx={{
                      display: "flex",
                      justifyContent: isUser ? "flex-end" : "flex-start",
                    }}
                  >
                    <Box
                      className={[
                        "chat-message-bubble",
                        !isUser && message.streaming ? "chat-message-bubble--streaming" : "",
                      ]
                        .filter(Boolean)
                        .join(" ")}
                      sx={{
                        maxWidth: { xs: "86%", sm: "68%" },
                        px: 1.45,
                        py: 1.05,
                        borderRadius: isUser
                          ? "16px 16px 5px 16px"
                          : "16px 16px 16px 5px",
                        border: isUser
                          ? "none"
                          : "1px solid var(--card-glass-border)",
                        backgroundColor: isUser
                          ? "var(--primary)"
                          : "var(--window-group-surface)",
                        color: message.error
                          ? "var(--semantic-danger)"
                          : isUser
                            ? "var(--primary-fg)"
                            : "var(--text-primary)",
                        boxShadow: isUser
                          ? "0 6px 16px -6px color-mix(in srgb, var(--primary) 42%, transparent)"
                          : "0 4px 14px -6px rgba(15, 23, 42, 0.08)",
                      }}
                    >
                      {showActivity ? (
                        <ChatStreamActivity label={t("chat.thinking")} />
                      ) : !isUser && !message.error ? (
                        <ChatMarkdownMessage markdown={text} />
                      ) : (
                        <Typography
                          sx={{
                            whiteSpace: "pre-wrap",
                            overflowWrap: "anywhere",
                            fontSize: "var(--font-size-body-sm)",
                            lineHeight: 1.55,
                          }}
                        >
                          {text}
                        </Typography>
                      )}
                      {showStreamingCaret ? <ChatStreamCaret /> : null}
                      <Typography
                        sx={{
                          mt: 0.45,
                          color: isUser
                            ? "color-mix(in srgb, var(--primary-fg) 76%, transparent)"
                            : "var(--text-tertiary)",
                          fontSize: 11,
                          fontWeight: 700,
                          textAlign: "right",
                        }}
                      >
                        {time}
                      </Typography>
                    </Box>
                  </Box>
                );
              })}
            </Stack>

            <Box
              sx={{
                p: { xs: 1.2, sm: 1.5 },
                borderTop: "1px solid var(--form-outline-rest)",
                backgroundColor: "transparent",
              }}
            >
              <TextField
                fullWidth
                multiline
                maxRows={4}
                value={draft}
                onChange={(event) => setDraft(event.target.value)}
                placeholder={t("chat.inputPlaceholder")}
                onKeyDown={(event) => {
                  if (event.key === "Enter" && !event.shiftKey) {
                    event.preventDefault();
                    sendDraft();
                  }
                }}
                InputProps={{
                  endAdornment: (
                    <InputAdornment position="end">
                      <IconButton
                        aria-label={t("chat.send")}
                        onClick={sendDraft}
                        disabled={!draft.trim() || isStreaming || !canAccessProtectedApis}
                        sx={{
                          color: "var(--primary)",
                          borderRadius: "var(--radius-chip)",
                        }}
                      >
                        <SendRoundedIcon fontSize="small" />
                      </IconButton>
                    </InputAdornment>
                  ),
                }}
              />
            </Box>
          </Box>
        </Box>
  );

  if (windowMode) {
    return (
      <OsAppWindow
        windowId="chat"
        icon={<Os3dIcon src={OS_ICON_NAV["/channels-config"]} sx={{ width: 20, height: 20 }} />}
        title={t("chat.title")}
        subtitle={activeConversation?.title}
        headerRight={newSessionBtn}
        defaultWidth="min(980px, calc(100% - 48px))"
        defaultHeight="min(680px, calc(100% - 40px))"
      >
        {chatBody}
      </OsAppWindow>
    );
  }

  return (
    <OsWindowDialog
      open={open}
      onClose={() => {
        if (!shouldCloseChatDialog("explicit")) return;
        handleClose();
      }}
      onModalClose={handleModalClose}
      onMinimize={onMinimize}
      minimizeLabel={t("chat.minimize")}
      fullScreen={fullScreen}
      onToggleFullScreen={() => setFullScreen((value) => !value)}
      fullScreenLabel={fullScreen ? t("chat.exitFullScreen") : t("chat.fullScreen")}
      closeLabel={t("chat.close")}
      maxWidth={false}
      fullWidth={false}
      titleId={CHAT_DIALOG_TITLE_ID}
      icon={<Os3dIcon src={OS_ICON_NAV["/channels-config"]} sx={{ width: 20, height: 20 }} />}
      title={t("chat.title")}
      subtitle={activeConversation?.title}
      headerRight={newSessionBtn}
      paperSx={{
        width: fullScreen ? "100vw" : "min(1040px, calc(100vw - 28px))",
        height: fullScreen ? "100vh" : "min(700px, calc(100vh - 96px))",
        maxWidth: "100vw",
        maxHeight: "100vh",
        m: fullScreen ? 0 : 2,
      }}
    >
      {chatBody}
    </OsWindowDialog>
  );
}
