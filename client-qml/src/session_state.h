#pragma once
// Several sessions in one process (src/per_session.rs): what a video item
// shares with the decoder that feeds it is kept once for each session.

extern "C" {
// The session of this thread: a decoder's thread is its session's.
int lunaris_current_session();
// This thread works for `session` from now on; returns the one before.
int lunaris_enter_session(int session);
// This thread's session is the one whose tab is shown. The items draw under
// the scene, whether they are visible or not: one behind draws nothing.
bool lunaris_session_in_front();
}

// As many as per_session.rs holds (MOST).
constexpr int LUNARIS_MOST_SESSIONS = 17;

// The item's own calls (the window's signals, on whichever thread) are for
// its session.
class SessionScope {
public:
    explicit SessionScope(int session) : m_before(lunaris_enter_session(session)) {}
    ~SessionScope() { lunaris_enter_session(m_before); }
    SessionScope(const SessionScope &) = delete;
    SessionScope &operator=(const SessionScope &) = delete;

private:
    int m_before;
};

template <typename State>
class PerSession {
public:
    State *operator->() { return &m_states[lunaris_current_session()]; }

private:
    State m_states[LUNARIS_MOST_SESSIONS];
};
