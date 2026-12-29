// Asks an HTTP/1.1 server for as much as it can give, with many requests
// on the way at once on each connection (pipelining).
//
//	cc -O2 -pthread -o pipeline pipeline.c
//	pipeline <port> <threads> <connections of each> <requests at once> <seconds>
//
// It prints millions of requests answered in a second. Every answer is
// compared with the first, byte for byte but for the date; one that
// differs, or a server that is silent for a second, stops the program.
// It does little for each answer, so that the server is the limit and
// not this program. For Linux (`epoll`). Browsers do not pipeline: what
// this measures is the cost of a request in the server, with the cost of
// the system shared by many.
//
// The server is `examples/http/server.nx`, with `BATCH=65536`.
#define _GNU_SOURCE
#include <arpa/inet.h>
#include <errno.h>
#include <netinet/tcp.h>
#include <pthread.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/epoll.h>
#include <sys/socket.h>
#include <time.h>
#include <unistd.h>
static int port, conns, depth; static double secs;
static const char REQ[] = "GET /hello?name=NEXUS HTTP/1.1\r\nHost: 127.0.0.1:8080\r\n\r\n";
static char first[4096]; static int len, date;
static double now(void){struct timespec t;clock_gettime(CLOCK_MONOTONIC,&t);return t.tv_sec+t.tv_nsec/1e9;}
static void die(const char*m){fprintf(stderr,"pipe: %s (%s)\n",m,strerror(errno));exit(1);}
static int dial(void){int f=socket(AF_INET,SOCK_STREAM,0);struct sockaddr_in a={.sin_family=AF_INET,.sin_port=htons(port)};
 a.sin_addr.s_addr=htonl(INADDR_LOOPBACK);if(connect(f,(void*)&a,sizeof a))die("connect");int on=1;setsockopt(f,IPPROTO_TCP,TCP_NODELAY,&on,sizeof on);return f;}
struct c{int fd,have,due;char*buf;};
static void ask(struct c*c,const char*b,int n){int at=0;while(at<n){ssize_t w=send(c->fd,b+at,n-at,MSG_NOSIGNAL);if(w<=0)die("send");at+=w;}c->due=depth;}
static void*run(void*x){long*out=x;long done=0;int rl=sizeof REQ-1,n=rl*depth;char*all=malloc(n);for(int i=0;i<depth;i++)memcpy(all+i*rl,REQ,rl);
 int room=len*depth;int ep=epoll_create1(0);struct c*cs=calloc(conns,sizeof*cs);
 for(int i=0;i<conns;i++){cs[i].fd=dial();cs[i].buf=malloc(room);struct epoll_event e={.events=EPOLLIN,.data.ptr=&cs[i]};epoll_ctl(ep,EPOLL_CTL_ADD,cs[i].fd,&e);}
 double end=now()+secs;for(int i=0;i<conns;i++)ask(&cs[i],all,n);
 struct epoll_event ev[64];while(now()<end){int k=epoll_wait(ep,ev,64,1000);if(k==0)die("no answer for a second");
  for(int i=0;i<k;i++){struct c*c=ev[i].data.ptr;ssize_t r=recv(c->fd,c->buf+c->have,room-c->have,0);if(r<=0)die("recv");c->have+=r;int at=0;
   while(c->have-at>=len){const char*p=c->buf+at;if(memcmp(p,first,date)||memcmp(p+date+29,first+date+29,len-date-29))die("a wrong answer");at+=len;done++;c->due--;}
   memmove(c->buf,c->buf+at,c->have-at);c->have-=at;if(c->due==0){if(c->have)die("bytes too many");ask(c,all,n);}}}
 *out=done;return 0;}
int main(int c,char**v){if(c<6)return 2;port=atoi(v[1]);int th=atoi(v[2]);conns=atoi(v[3]);depth=atoi(v[4]);secs=atof(v[5]);
 int f=dial();if(send(f,REQ,sizeof REQ-1,0)<0)die("send");usleep(200000);len=recv(f,first,sizeof first-1,0);if(len<=0)die("first");close(f);
 char*d=strstr(first,"Date: ");if(!d||!strstr(first,"200 OK")||!strstr(first,"Hello, NEXUS!"))die("first answer");date=d+6-first;
 pthread_t t[256];long n[256]={0},sum=0;double s=now();for(int i=0;i<th;i++)pthread_create(&t[i],0,run,&n[i]);for(int i=0;i<th;i++){pthread_join(t[i],0);sum+=n[i];}
 printf("%.2f\n",sum/(now()-s)/1e6);}
