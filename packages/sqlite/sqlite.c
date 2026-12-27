// What `lib.nx` needs from SQLite, with plain values on both sides.
// A handle that NEXUS holds is a `struct conn *` or a `sqlite3_stmt *`.

#include <sqlite3.h>
#include <stddef.h>
#include <stdint.h>
#include <string.h>

// A connection, and the statements it keeps ready. Preparing a
// statement is most of the cost of a small one, and a program runs
// the same few again and again, so a statement that is finished is
// kept, and the next call with the same text gets it back.
#define MOST_KEPT 32

struct kept {
    char *text;
    int32_t length;
    sqlite3_stmt *statement;
    // In use between `nxsqlite_prepare` and `nxsqlite_finish`.
    int busy;
    // When it was last asked for, to choose which one makes room.
    uint64_t used;
};

// Statements in use that are not kept, because every kept one was in
// use when they were made.
#define MOST_LOOSE 32

struct conn {
    sqlite3 *db;
    struct kept kept[MOST_KEPT];
    int count;
    uint64_t clock;
    sqlite3_stmt *loose[MOST_LOOSE];
    int loose_count;
    // The last `nxsqlite_prepare` had no room for one more statement.
    int full;
};

// A statement that is not kept is in use from here on, if there is
// room to know of it; else it is ended and NULL is given.
static sqlite3_stmt *loose(struct conn *conn, sqlite3_stmt *statement) {
    if (conn->loose_count == MOST_LOOSE) {
        sqlite3_finalize(statement);
        conn->full = 1;
        return NULL;
    }
    conn->loose[conn->loose_count++] = statement;
    return statement;
}

// True if the statement is one that this connection has in use. Only
// the address is compared, so any address may be asked about: a cursor
// is a value of the program, and it may come from another connection
// or from a statement that has ended.
int32_t nxsqlite_owns(void *handle, void *statement) {
    struct conn *conn = handle;
    for (int i = 0; i < conn->count; i++) {
        if (conn->kept[i].statement == statement) {
            return conn->kept[i].busy;
        }
    }
    for (int i = 0; i < conn->loose_count; i++) {
        if (conn->loose[i] == statement) {
            return 1;
        }
    }
    return 0;
}

// True if the last `nxsqlite_prepare` gave NULL because the connection
// has as many statements in use as it can know of.
int32_t nxsqlite_full(void *handle) {
    return ((struct conn *)handle)->full;
}

static void forget(struct conn *conn, int at) {
    sqlite3_finalize(conn->kept[at].statement);
    sqlite3_free(conn->kept[at].text);
    conn->kept[at] = conn->kept[--conn->count];
}

// Finishes the statements that are kept and not in use.
static void forget_idle(struct conn *conn) {
    for (int i = conn->count - 1; i >= 0; i--) {
        if (!conn->kept[i].busy) {
            forget(conn, i);
        }
    }
}

// `how`: 0 to read only, 1 to read and write a file that is there,
// 2 to make the file if it is not. SQLite gives a handle even when it
// could not open the file, so that the reason can be read from it; the
// connection is closed either way. NULL only without memory.
void *nxsqlite_open(const char *path, int32_t how) {
    struct conn *conn = sqlite3_malloc(sizeof *conn);
    if (conn == NULL) {
        return NULL;
    }
    memset(conn, 0, sizeof *conn);
    int flags = how == 0 ? SQLITE_OPEN_READONLY
              : how == 1 ? SQLITE_OPEN_READWRITE
                         : SQLITE_OPEN_READWRITE | SQLITE_OPEN_CREATE;
    int code = sqlite3_open_v2(path, &conn->db, flags | SQLITE_OPEN_URI, NULL);
    if (conn->db == NULL) {
        sqlite3_free(conn);
        return NULL;
    }
    if (code == SQLITE_OK) {
        sqlite3_extended_result_codes(conn->db, 1);
    }
    return conn;
}

int32_t nxsqlite_code(void *handle) {
    return handle == NULL ? SQLITE_NOMEM : sqlite3_extended_errcode(((struct conn *)handle)->db);
}

const char *nxsqlite_message(void *handle) {
    return handle == NULL ? "out of memory" : sqlite3_errmsg(((struct conn *)handle)->db);
}

// 0 if the connection is closed. If a statement of it is in use, the
// connection stays open and the code says so.
int32_t nxsqlite_close_now(void *handle) {
    struct conn *conn = handle;
    forget_idle(conn);
    int code = sqlite3_close(conn->db);
    if (code == SQLITE_OK) {
        sqlite3_free(conn);
    }
    return code;
}

void nxsqlite_close(void *handle) {
    struct conn *conn = handle;
    // Every statement, in use or not: nothing can use them after this.
    while (conn->count > 0) {
        forget(conn, conn->count - 1);
    }
    while (conn->loose_count > 0) {
        sqlite3_finalize(conn->loose[--conn->loose_count]);
    }
    sqlite3_close_v2(conn->db);
    sqlite3_free(conn);
}

void nxsqlite_wait(void *handle, int32_t milliseconds) {
    sqlite3_busy_timeout(((struct conn *)handle)->db, milliseconds);
}

// How many statements the connection keeps ready.
int32_t nxsqlite_kept(void *handle) {
    return ((struct conn *)handle)->count;
}

// The statement, or NULL. NULL with a code of 0 on the connection
// means that the text was not exactly one statement: it was empty, or
// something follows the first statement.
void *nxsqlite_prepare(void *handle, const char *text, int32_t length) {
    struct conn *conn = handle;
    conn->clock++;
    conn->full = 0;
    for (int i = 0; i < conn->count; i++) {
        struct kept *kept = &conn->kept[i];
        if (!kept->busy && kept->length == length && memcmp(kept->text, text, (size_t)length) == 0) {
            kept->busy = 1;
            kept->used = conn->clock;
            return kept->statement;
        }
    }
    sqlite3_stmt *statement = NULL;
    const char *rest = NULL;
    if (sqlite3_prepare_v2(conn->db, text, length, &statement, &rest) != SQLITE_OK) {
        return NULL;
    }
    for (; statement != NULL && rest < text + length; rest++) {
        char c = *rest;
        if (c != ' ' && c != '\t' && c != '\n' && c != '\r' && c != ';') {
            sqlite3_finalize(statement);
            return NULL;
        }
    }
    if (statement == NULL) {
        return NULL;
    }
    // Room for it: the one that was asked for longest ago goes, if the
    // connection keeps as many as it may. If all of those are in use,
    // this one is not kept, and `nxsqlite_finish` ends it.
    if (conn->count == MOST_KEPT) {
        int oldest = -1;
        for (int i = 0; i < conn->count; i++) {
            if (!conn->kept[i].busy && (oldest < 0 || conn->kept[i].used < conn->kept[oldest].used)) {
                oldest = i;
            }
        }
        if (oldest < 0) {
            return loose(conn, statement);
        }
        forget(conn, oldest);
    }
    char *copy = sqlite3_malloc(length + 1);
    if (copy == NULL) {
        return loose(conn, statement);
    }
    memcpy(copy, text, (size_t)length);
    struct kept *kept = &conn->kept[conn->count++];
    kept->text = copy;
    kept->length = length;
    kept->statement = statement;
    kept->busy = 1;
    kept->used = conn->clock;
    return statement;
}

// The statement is done with: one that is kept is made ready for its
// next use, which also ends the lock it holds on the database; one
// that is not is ended. An address that is not a statement in use on
// this connection is left alone.
void nxsqlite_finish(void *handle, void *statement) {
    struct conn *conn = handle;
    for (int i = 0; i < conn->count; i++) {
        if (conn->kept[i].statement == statement) {
            if (conn->kept[i].busy) {
                sqlite3_reset(statement);
                sqlite3_clear_bindings(statement);
                conn->kept[i].busy = 0;
            }
            return;
        }
    }
    for (int i = 0; i < conn->loose_count; i++) {
        if (conn->loose[i] == statement) {
            sqlite3_finalize(statement);
            conn->loose[i] = conn->loose[--conn->loose_count];
            return;
        }
    }
}

// How many parameters the statement has.
int32_t nxsqlite_wants(void *statement) {
    return sqlite3_bind_parameter_count(statement);
}

int32_t nxsqlite_bind_null(void *statement, int32_t at) {
    return sqlite3_bind_null(statement, at);
}

int32_t nxsqlite_bind_int(void *statement, int32_t at, int64_t value) {
    return sqlite3_bind_int64(statement, at, value);
}

int32_t nxsqlite_bind_real(void *statement, int32_t at, double value) {
    return sqlite3_bind_double(statement, at, value);
}

// SQLite copies the bytes, so the caller may release them.
int32_t nxsqlite_bind_text(void *statement, int32_t at, const char *bytes, int32_t length) {
    return sqlite3_bind_text(statement, at, bytes, length, SQLITE_TRANSIENT);
}

int32_t nxsqlite_bind_blob(void *statement, int32_t at, const char *bytes, int32_t length) {
    // A NULL address would bind a null; an empty blob is not a null.
    return sqlite3_bind_blob(statement, at, length == 0 ? "" : bytes, length, SQLITE_TRANSIENT);
}

// 1 if there is a row to read, 0 at the end, -1 for a failure.
int32_t nxsqlite_step(void *statement) {
    int code = sqlite3_step(statement);
    return code == SQLITE_ROW ? 1 : code == SQLITE_DONE ? 0 : -1;
}

int32_t nxsqlite_columns(void *statement) {
    return sqlite3_column_count(statement);
}

const char *nxsqlite_column_name(void *statement, int32_t at) {
    const char *name = sqlite3_column_name(statement, at);
    return name == NULL ? "" : name;
}

// 1 a whole number, 2 a number, 3 text, 4 bytes, 5 null.
int32_t nxsqlite_kind(void *statement, int32_t at) {
    return sqlite3_column_type(statement, at);
}

int64_t nxsqlite_int(void *statement, int32_t at) {
    return sqlite3_column_int64(statement, at);
}

double nxsqlite_real(void *statement, int32_t at) {
    return sqlite3_column_double(statement, at);
}

// The address first and the length after it, as SQLite asks.
const void *nxsqlite_bytes(void *statement, int32_t at) {
    return sqlite3_column_blob(statement, at);
}

int32_t nxsqlite_length(void *statement, int32_t at) {
    return sqlite3_column_bytes(statement, at);
}

int64_t nxsqlite_changed(void *handle) {
    return sqlite3_changes64(((struct conn *)handle)->db);
}

int64_t nxsqlite_last_id(void *handle) {
    return sqlite3_last_insert_rowid(((struct conn *)handle)->db);
}

// ---- a connection that goes back to its pool ----

// Makes a connection fit for its next user, and says whether it is.
// What its last user left undone is undone: a transaction that was not
// ended must not become a part of the next user's work. The pool
// itself is in `lib.nx`. SQLite allows a connection to move between
// threads as long as two never use it at once and no statement of it
// is open. A call that failed between `start` and `end` leaves one
// open, with the lock that it holds: it is closed here.
int32_t nxsqlite_clean(void *handle) {
    struct conn *db = handle;
    for (int i = 0; i < db->count; i++) {
        if (db->kept[i].busy) {
            sqlite3_reset(db->kept[i].statement);
            sqlite3_clear_bindings(db->kept[i].statement);
            db->kept[i].busy = 0;
        }
    }
    while (db->loose_count > 0) {
        sqlite3_finalize(db->loose[--db->loose_count]);
    }
    int clean = sqlite3_get_autocommit(db->db) || sqlite3_exec(db->db, "ROLLBACK", NULL, NULL, NULL) == SQLITE_OK;
    sqlite3_busy_timeout(db->db, 5000);
    return clean;
}
