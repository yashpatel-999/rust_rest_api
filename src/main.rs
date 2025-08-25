use std::fmt;

use actix_web::{middleware::Logger,web,App,HttpServer, Responder, HttpResponse,http::StatusCode,error::ResponseError,get,post,put,delete};
use env_logger;
use dotenvy::dotenv;
use serde::{Deserialize, Serialize};
use sqlx::{PgPool,postgres::PgPoolOptions,FromRow};
use sqlx::Error as SqlxError;


pub async fn establish_connection()->Result<PgPool,sqlx::Error>{
    let database_url:&str="postgres://yash:password123@localhost:5432/rustdb";
    PgPoolOptions::new()
    .max_connections(10)
    .connect(&database_url)
    .await
}
async fn index_page()->&'static str{
    "Welcome To The Blog Post API"
}

#[derive(Serialize,Deserialize,Debug,FromRow)]
pub struct BlogPost{
    id:i32,
    title:String,
    content:String,
    author:String,
}

#[derive(Serialize,Deserialize,Debug,FromRow)]
pub struct NewBlogpost{
    title:String,
    content:String,
    author:String,
}

pub async fn create_post(pool:& PgPool,post:&NewBlogpost)->Result<BlogPost,sqlx::Error>{
    let post=sqlx::query_as::<_,BlogPost>(
        "INSERT INTO blog_posts (title,content,author) VALUES ($1,$2,$3) RETURNING *",
    ).bind(&post.title)
    .bind(&post.content)
    .bind(&post.author)
    .fetch_one(pool)
    .await?;
    Ok(post)

}
pub async fn get_posts(pool:&PgPool)->Result<Vec<BlogPost>,sqlx::Error>{
    sqlx::query_as::<_,BlogPost>("SELECT * FROM blog_posts")
    .fetch_all(pool)
    .await
} 

pub async fn get_post(pool: &PgPool,id:i32)->Result<BlogPost,sqlx::Error>{
    sqlx::query_as::<_,BlogPost>("SELECT * FROM blog_posts WHERE id =$1")
    .bind(id)
    .fetch_one(pool)
    .await
}

pub async fn update_post(pool:&PgPool,id:i32,post:&BlogPost)->Result<(),sqlx::Error>{
    let q="UPDATE blog_posts  SET title =$1, content=$2, author=$3 WHERE id=$4";
    sqlx::query(q)
    .bind(&post.title)
    .bind(&post.content)
    .bind(&post.author)
    .bind(&id)
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn delete_post(pool:&PgPool,id:i32)->Result<(),sqlx::Error>{
    let q="DELETE FROM blog_posts WHERE id=$1";
    sqlx::query(q)
    .bind(&id)
    .execute(pool)
    .await?;
    Ok(())
}

#[derive(Serialize,Deserialize,Debug )]
enum ApiError{
    InteralError(String),
    DatabaseError(String),
    NotFound(String),
    ValidationError(String),
}
impl ResponseError for ApiError{
    fn error_response(&self)->actix_web::HttpResponse<actix_web::body::BoxBody>{
        match self {
            ApiError::InteralError(msg)=>actix_web::HttpResponse::InternalServerError().json(msg),
            ApiError::DatabaseError(msg)=>actix_web::HttpResponse::InternalServerError().json(msg),
            ApiError::NotFound(msg)=>actix_web::HttpResponse::NotFound().json(msg),
            ApiError::ValidationError(msg)=>actix_web::HttpResponse::BadRequest().json(msg),

        }
    }
    fn status_code(&self) -> StatusCode {
        match self{
            ApiError::InteralError(_)=>StatusCode::INTERNAL_SERVER_ERROR,
            ApiError::DatabaseError(_)=>StatusCode::INTERNAL_SERVER_ERROR,
            ApiError::NotFound(_)=>StatusCode::NOT_FOUND,
            ApiError::ValidationError(_)=>StatusCode::BAD_REQUEST,
        }
    }
}
impl fmt::Display for ApiError{
    fn fmt(&self,f:&mut fmt::Formatter<'_>)->fmt::Result{
        match self{
            ApiError::InteralError(msg)=>write!(f,"Internal Server Error: {}",msg),
            ApiError::DatabaseError(msg)=>write!(f,"Database Error: {}",msg),
            ApiError::NotFound(msg)=>write!(f,"Not Found: {}",msg),
            ApiError::ValidationError(msg)=>write!(f,"Validation Error: {}",msg),
        }
    }
}
impl From<SqlxError> for ApiError{
    fn from(e: SqlxError)-> Self{
        ApiError::DatabaseError(format!("Databse error: {}",e))
    }
}


#[post("/blog")]
async fn create_blogpost(data:web::Data<PgPool>,new_post:web::Json<NewBlogpost>)->Result<impl Responder,ApiError>{
    let post=create_post(&data, &new_post).await.expect("Failed To Create Post");
    Ok(HttpResponse::Ok().json(post))
}

#[get("/blog")]
async fn get_all_blogposts(data:web::Data<PgPool>)->Result<impl Responder,ApiError>{
    let posts=get_posts(&data).await.map_err(ApiError::from)?;
    Ok(HttpResponse::Ok().json(posts))
}

#[get("/blog/{id}")]
async fn read_blogpost(data:web::Data<PgPool>,path:web::Path<i32>)->Result<impl Responder,ApiError>{
    match get_post(&data,path.into_inner()).await{
        Ok(post)=>Ok(HttpResponse::Ok().json(post)),
        Err(e)=> {
            if let sqlx::Error::RowNotFound= e{
            Err(ApiError::NotFound("Detail Not Found".to_string()))
            } else {
                {
                    Err(ApiError::from(e))
                }
            }
        }
    }
}

#[put("/blog/{id}")]
async fn update_blogpost(
    data:web::Data<PgPool>,
    path:web::Path<i32>,
    updated_post:web::Json<BlogPost>,
)->Result<impl Responder,ApiError>{
    update_post(&data,path.into_inner(),&updated_post).await.map_err(ApiError::from)?;
    Ok(HttpResponse::Ok().json(()))
}

#[delete("/blog/{id}")]
async fn delete_blogpost(data:web::Data<PgPool>,path:web::Path<i32>)->Result<impl Responder,ApiError>{
    match delete_post(&data,path.into_inner()).await{
        Ok(_)=>Ok(HttpResponse::Ok().json(())),
        Err(e)=> {
            if let sqlx::Error::RowNotFound= e{
            Err(ApiError::NotFound("Detail Not Found".to_string()))
            } else {
                {
                    Err(ApiError::from(e))
                }
            }
        }
}
}

#[actix_web::main]
async fn main()->Result<(),std::io::Error>{
    if std::env::var_os("RUST_LOG").is_none()
    {
            unsafe {
                std::env::set_var("RUST_LOG","info");
            }
    }
    dotenv().ok();
    env_logger::init_from_env(env_logger::Env::new().default_filter_or("info"));

    let pool=establish_connection().await.expect("Failed To Connect");

    HttpServer::new(move||{
        App::new()
        .app_data(web::Data::new(pool.clone()))
        .wrap(Logger::default())
        .route("/",web::get().to(index_page))
        .service(create_blogpost)
        .service(get_all_blogposts)
        .service(read_blogpost)
        .service(update_blogpost)
        .service(delete_blogpost)
    })
    .bind("127.0.0.1:8080")?
    .run()
    .await
}