// What `lib.nx` needs from SQLite, with plain values on both sides.
// A handle that NEXUS holds is a `sqlite3 *` or a `sqlite3_stmt *`.

#include <pthread.h>
#include <sqlite3.h>
#include <stddef.h>
#include <stdint.h>

// `how`: 0 to read only, 1 to read and write a file that is there,
// 2 to make the file if it is not. SQLite gives a handle even when it
// could not open the file, so that the reason can be read from it; the
// handle is closed either way.
void *nxsqlite_open(const char *path, int32_t how) {
    sqlite3 *db = NULL;
    int flags = how == 0 ? SQLITE_OPEN_READONLY
              : how == 1 ? SQLITE_OPEN_READWRITE
                         : SQLITE_OPEN_READWRITE | SQLITE_OPEN_CREATE;
    int code = sqlite3_open_v2(path, &db, flags | SQLITE_OPEN_URI, NULL);
    if (db != NULL && code == SQLITE_OK) {
        sqlite3_extended_result_codes(db, 1);
    }
    return db;
}

int32_t nxsqlite_code(void *db) {
    return db == NULL ? SQLITE_NOMEM : sqlite3_extended_errcode(db);
}

const char *nxsqlite_message(void *db) {
    return db == NULL ? "out of memory" : sqlite3_errmsg(db);
}

// 0 if the handle is closed. If a statement of it is not finished, the
// handle stays open and the code says so.
int32_t nxsqlite_close_now(void *db) {
    return sqlite3_close(db);
}

void nxsqlite_close(void *db) {
    // `_v2` closes the handle once its last statement is finished, so a
    // statement that outlives it cannot use memory that was released.
    sqlite3_close_v2(db);
}

void nxsqlite_wait(void *db, int32_t milliseconds) {
    sqlite3_busy_timeout(db, milliseconds);
}

// The statement, or NULL. NULL with a code of 0 on the handle means
// that the text was not exactly one statement: it was empty, or
// something follows the first statement.
void *nxsqlite_prepare(void *db, const char *text, int32_t length) {
    sqlite3_stmt *statement = NULL;
    const char *rest = NULL;
    if (sqlite3_prepare_v2(db, text, length, &statement, &rest) != SQLITE_OK) {
        return NULL;
    }
    for (; statement != NULL && rest < text + length; rest++) {
        char c = *rest;
        if (c != ' ' && c != '\t' && c != '\n' && c != '\r' && c != ';') {
            sqlite3_finalize(statement);
            return NULL;
        }
    }
    return statement;
}

void nxsqlite_finish(void *statement) {
    sqlite3_finalize(statement);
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

int64_t nxsqlite_changed(void *db) {
    return sqlite3_changes64(db);
}

int64_t nxsqlite_last_id(void *db) {
    return sqlite3_last_insert_rowid(db);
}

// ---- connections kept for the next user ----
//
// NEXUS has no value that threads change together, so the connections
// that wait for their next user are kept here, behind a lock. One that
// is taken belongs to the thread that took it until it is given back;
// SQLite allows a connection to move between threads as long as two
// never use it at once and no statement of it is open, and `lib.nx`
// finishes every statement before it returns.

#define MOST_IDLE 256

static pthread_mutex_t idle_lock = PTHREAD_MUTEX_INITIALIZER;
static struct { sqlite3 *db; int64_t pool; } idle[MOST_IDLE];
static int idle_count;
static int64_t pools;

// A number for a new pool, never 0.
int64_t nxsqlite_pool_new(void) {
    pthread_mutex_lock(&idle_lock);
    int64_t pool = ++pools;
    pthread_mutex_unlock(&idle_lock);
    return pool;
}

// A connection of the pool that nobody uses, the one given back last,
// or NULL.
void *nxsqlite_pool_take(int64_t pool) {
    sqlite3 *db = NULL;
    pthread_mutex_lock(&idle_lock);
    for (int i = idle_count - 1; i >= 0; i--) {
        if (idle[i].pool == pool) {
            db = idle[i].db;
            idle[i] = idle[--idle_count];
            break;
        }
    }
    pthread_mutex_unlock(&idle_lock);
    return db;
}

// Keeps a connection for the next user, unless the pool already keeps
// `most`; then, or if the connection cannot be made clean, it is
// closed. What its last user left undone is undone first: a
// transaction that was not ended must not become a part of the next
// user's work.
void nxsqlite_pool_give(int64_t pool, void *handle, int32_t most) {
    sqlite3 *db = handle;
    int clean = sqlite3_get_autocommit(db) || sqlite3_exec(db, "ROLLBACK", NULL, NULL, NULL) == SQLITE_OK;
    sqlite3_busy_timeout(db, 5000);
    int kept = 0;
    pthread_mutex_lock(&idle_lock);
    if (clean && idle_count < MOST_IDLE) {
        int held = 0;
        for (int i = 0; i < idle_count; i++) {
            held += idle[i].pool == pool;
        }
        if (held < most) {
            idle[idle_count].db = db;
            idle[idle_count].pool = pool;
            idle_count++;
            kept = 1;
        }
    }
    pthread_mutex_unlock(&idle_lock);
    if (!kept) {
        sqlite3_close_v2(db);
    }
}

// Closes the connections of the pool that nobody uses, and says how
// many there were.
int32_t nxsqlite_pool_drain(int64_t pool) {
    int32_t closed = 0;
    for (;;) {
        sqlite3 *db = nxsqlite_pool_take(pool);
        if (db == NULL) {
            return closed;
        }
        sqlite3_close_v2(db);
        closed++;
    }
}
